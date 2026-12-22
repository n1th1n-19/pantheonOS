//! Ra, the PantheonOS interface: Slint's software renderer, fed by a Wayland layer surface.
//!
//! This crate holds the parts that do not need a compositor: the pixel format, the touch to
//! pointer mapping and the Slint platform. `run` (in the binary) connects them to phoc.

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType, TargetPixel,
};
use slint::platform::{PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};

slint::include_modules!();

/// One pixel as `wl_shm` ARGB8888 expects it: 0xAARRGGBB in a native-endian `u32`.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Argb(pub u32);

impl TargetPixel for Argb {
    fn blend(&mut self, c: PremultipliedRgbaColor) {
        let keep = 255 - c.alpha as u32;
        let d = self.0;
        let ch =
            |s: u8, shift: u32| (s as u32 + ((d >> shift) & 0xff) * keep / 255).min(255) << shift;
        self.0 = 0xff00_0000 | ch(c.red, 16) | ch(c.green, 8) | ch(c.blue, 0);
    }

    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Argb(0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32)
    }
}

/// Turns Wayland touch points into Slint pointer events. Only the first finger down is followed
/// until it lifts; Ra has no multi-touch gestures.
#[derive(Debug, Default)]
pub struct Touch {
    finger: Option<i32>,
    at: LogicalPosition,
}

impl Touch {
    pub fn down(&mut self, id: i32, x: f32, y: f32) -> Vec<WindowEvent> {
        if self.finger.is_some() {
            return Vec::new();
        }
        self.finger = Some(id);
        self.at = LogicalPosition::new(x, y);
        vec![
            WindowEvent::PointerMoved { position: self.at },
            WindowEvent::PointerPressed {
                position: self.at,
                button: PointerEventButton::Left,
            },
        ]
    }

    pub fn motion(&mut self, id: i32, x: f32, y: f32) -> Vec<WindowEvent> {
        if self.finger != Some(id) {
            return Vec::new();
        }
        self.at = LogicalPosition::new(x, y);
        vec![WindowEvent::PointerMoved { position: self.at }]
    }

    pub fn up(&mut self, id: i32) -> Vec<WindowEvent> {
        if self.finger != Some(id) {
            return Vec::new();
        }
        self.finger = None;
        vec![
            WindowEvent::PointerReleased {
                position: self.at,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerExited,
        ]
    }

    /// The compositor took the touch away (a gesture of its own): leave without a click.
    pub fn cancel(&mut self) -> Vec<WindowEvent> {
        match self.finger.take() {
            Some(_) => vec![WindowEvent::PointerExited],
            None => Vec::new(),
        }
    }
}

/// Finger position at a chosen time, blended from the last two touch samples. The panel draws
/// 60 frames a second and the touchscreen reports 120 times a second, so the samples per frame vary;
/// drawing each frame at "now minus a little" keeps the steps even (Android does the same).
#[derive(Debug, Default)]
pub struct Resample {
    last: Option<(f64, f32, f32)>,
    before: Option<(f64, f32, f32)>,
}

impl Resample {
    /// A sample `(x, y)` taken at `time` ms.
    pub fn push(&mut self, time: f64, x: f32, y: f32) {
        self.before = self.last;
        self.last = Some((time, x, y));
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Where the finger was, or is predicted to be, at `time` ms.
    pub fn at(&self, time: f64) -> Option<(f32, f32)> {
        let (t1, x1, y1) = self.last?;
        let Some((t0, x0, y0)) = self.before else {
            return Some((x1, y1));
        };
        let gap = t1 - t0;
        // samples too close or too far apart give a poor line between them
        // and a finger with no sample for a whole gap has stopped: no prediction
        if !(1.0..=20.0).contains(&gap) || time > t1 + gap {
            return Some((x1, y1));
        }
        let t = time.clamp(t0, t1 + gap / 2.0);
        let k = ((t - t0) / gap) as f32;
        Some((x0 + (x1 - x0) * k, y0 + (y1 - y0) * k))
    }
}

struct Platform {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl slint::platform::Platform for Platform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

/// Makes Ra's window Slint's only window. Call once per process, before creating components.
pub fn install() -> Rc<MinimalSoftwareWindow> {
    // Ra keeps its own full frame and copies it to whichever shm buffer is free.
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    slint::platform::set_platform(Box::new(Platform {
        window: window.clone(),
        start: Instant::now(),
    }))
    .expect("Slint platform already set");
    window
}

/// Redraws what changed into `frame` (`width` pixels a row). Returns the changed rectangle
/// (x, y, w, h), or `None` if nothing needed drawing.
pub fn render(
    window: &MinimalSoftwareWindow,
    frame: &mut [Argb],
    width: usize,
) -> Option<(i32, i32, i32, i32)> {
    let mut changed = None;
    window.draw_if_needed(|r| {
        let region = r.render(frame, width);
        let (o, s) = (region.bounding_box_origin(), region.bounding_box_size());
        changed = Some((o.x, o.y, s.width as i32, s.height as i32));
    });
    changed
}

/// Rows each shm buffer still lacks. Slint keeps one frame up to date, but Wayland swaps between
/// buffers, so a buffer must catch up on every change drawn while the other was on screen.
#[derive(Default)]
pub struct Stale {
    rows: Vec<std::ops::Range<usize>>,
}

impl Stale {
    /// A new buffer holds nothing yet; returns its index.
    pub fn add_buffer(&mut self, height: usize) -> usize {
        self.rows.push(0..height);
        self.rows.len() - 1
    }

    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// Rows that changed in the frame; every buffer now lacks them.
    pub fn damage(&mut self, rows: std::ops::Range<usize>) {
        for r in &mut self.rows {
            *r = if r.end <= r.start {
                rows.clone()
            } else {
                r.start.min(rows.start)..r.end.max(rows.end)
            };
        }
    }

    /// Rows buffer `i` must copy now; it is up to date afterwards.
    pub fn take(&mut self, i: usize) -> std::ops::Range<usize> {
        std::mem::replace(&mut self.rows[i], 0..0)
    }
}

/// Copies `rows` of a `width`-pixel frame into a buffer of the same shape.
pub fn copy_rows(dst: &mut [u8], frame: &[Argb], width: usize, rows: std::ops::Range<usize>) {
    let (a, b) = (rows.start * width, rows.end * width);
    // SAFETY: Argb is a transparent u32, so the slice is (b - a) * 4 initialised bytes.
    // shortcut: assumes a little-endian CPU, true for every phone Ra targets
    let src = unsafe { std::slice::from_raw_parts(frame[a..b].as_ptr().cast::<u8>(), (b - a) * 4) };
    dst[a * 4..b * 4].copy_from_slice(src);
}

/// Sets the window size; Slint lays the screen out again on the next render.
pub fn resize(window: &MinimalSoftwareWindow, width: u32, height: u32) {
    window.set_size(PhysicalSize::new(width, height));
    window.request_redraw();
}

/// The background of a card, as drawn (`#161614` in `ui/ra.slint`).
pub const CARD: u32 = 0xff16_1614;

/// The screen with only the time, drawn once at `width` x `height`.
pub fn still(width: usize, height: usize, time: &str) -> Vec<Argb> {
    still_with(width, height, time, &a2ui::View::default())
}

/// The screen with the time and `view`, drawn once at `width` x `height`.
pub fn still_with(width: usize, height: usize, time: &str, view: &a2ui::View) -> Vec<Argb> {
    let window = install();
    resize(&window, width as u32, height as u32);
    let ui = Ra::new().expect("Ra screen");
    ui.set_time(time.into());
    ui.set_blocks(blocks(view));
    ui.show().expect("show");
    let mut frame = vec![Argb(0xff00_0000); width * height];
    render(&window, &mut frame, width);
    frame
}

/// A flattened A2UI surface as the model `ui/ra.slint` draws.
pub fn blocks(view: &a2ui::View) -> slint::ModelRc<BlockData> {
    use a2ui::Leaf as L;
    let leaf = |l: &L| {
        let mut d = LeafData::default();
        match l {
            L::Text { id, text, variant } => {
                (d.kind, d.id, d.text, d.variant) =
                    ("text".into(), id.into(), text.into(), variant.into())
            }
            L::Button {
                id,
                scope,
                label,
                primary,
            } => {
                (d.kind, d.id, d.scope, d.text, d.primary) = (
                    "button".into(),
                    id.into(),
                    scope.into(),
                    label.into(),
                    *primary,
                )
            }
            L::CheckBox {
                id,
                scope,
                label,
                checked,
            } => {
                (d.kind, d.id, d.scope, d.text, d.checked) = (
                    "checkbox".into(),
                    id.into(),
                    scope.into(),
                    label.into(),
                    *checked,
                )
            }
            L::TextField {
                id,
                scope,
                label,
                value,
            } => {
                (d.kind, d.id, d.scope, d.text, d.value) = (
                    "textfield".into(),
                    id.into(),
                    scope.into(),
                    label.into(),
                    value.into(),
                )
            }
            L::Slider {
                id,
                scope,
                value,
                min,
                max,
            } => {
                (d.kind, d.id, d.scope, d.number, d.min, d.max) = (
                    "slider".into(),
                    id.into(),
                    scope.into(),
                    *value as f32,
                    *min as f32,
                    *max as f32,
                )
            }
            L::Divider => d.kind = "divider".into(),
        }
        d
    };
    fn model<T: Clone + 'static>(v: Vec<T>) -> slint::ModelRc<T> {
        slint::ModelRc::new(slint::VecModel::from(v))
    }
    model(
        view.blocks
            .iter()
            .map(|b| BlockData {
                card: b.card,
                rows: model(
                    b.rows
                        .iter()
                        .map(|r| RowData {
                            leaves: model(r.iter().map(leaf).collect()),
                        })
                        .collect(),
                ),
            })
            .collect(),
    )
}

/// Tells systemd (a `Type=notify` unit) that Ra is ready. `socket` is `$NOTIFY_SOCKET`: a path,
/// or `@name` for an abstract socket. Without one, Ra was not started by systemd.
pub fn notify_ready(socket: Option<&std::ffi::OsStr>) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::net::{SocketAddr, UnixDatagram};
    let Some(socket) = socket else { return Ok(()) };
    let addr = match socket.as_bytes() {
        [b'@', name @ ..] => {
            use std::os::linux::net::SocketAddrExt;
            SocketAddr::from_abstract_name(name)?
        }
        _ => SocketAddr::from_pathname(socket)?,
    };
    UnixDatagram::unbound()?.send_to_addr(b"READY=1", &addr)?;
    Ok(())
}

/// Applies an A2UI stream (one JSON message a line). Returns the surfaces, the id of the surface
/// created last (the one Ra shows) and one error a bad line; bad lines are skipped.
pub fn load(text: &str) -> (a2ui::Surfaces, Option<String>, Vec<String>) {
    let (mut surfaces, mut shown, mut errors) = (a2ui::Surfaces::default(), None, Vec::new());
    for (n, line) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        match surfaces.apply(line) {
            Ok(()) => {
                let created = serde_json::from_str::<serde_json::Value>(line)
                    .ok()
                    .and_then(|m| {
                        m.get("createSurface")?
                            .get("surfaceId")?
                            .as_str()
                            .map(String::from)
                    });
                shown = created.or(shown);
            }
            Err(e) => errors.push(format!("line {}: {e}", n + 1)),
        }
    }
    (surfaces, shown, errors)
}

/// Updates `model` to show `view` in place, if both have the same shape (same blocks, rows and
/// widgets): Slint then keeps its widgets, so a drag or press in progress continues. Returns
/// `false` when the shape changed; set a new [`blocks`] model then.
pub fn refresh(model: &slint::ModelRc<BlockData>, view: &a2ui::View) -> bool {
    use slint::Model;
    let new = blocks(view);
    let same = |a: &LeafData, b: &LeafData| a.kind == b.kind && a.id == b.id && a.scope == b.scope;
    let shape = model.row_count() == new.row_count()
        && model.iter().zip(new.iter()).all(|(a, b)| {
            a.card == b.card
                && a.rows.row_count() == b.rows.row_count()
                && a.rows.iter().zip(b.rows.iter()).all(|(ra, rb)| {
                    ra.leaves.row_count() == rb.leaves.row_count()
                        && ra
                            .leaves
                            .iter()
                            .zip(rb.leaves.iter())
                            .all(|(la, lb)| same(&la, &lb))
                })
        });
    if !shape {
        return false;
    }
    for (a, b) in model.iter().zip(new.iter()) {
        for (ra, rb) in a.rows.iter().zip(b.rows.iter()) {
            for (i, (la, lb)) in ra.leaves.iter().zip(rb.leaves.iter()).enumerate() {
                if la != lb {
                    ra.leaves.set_row_data(i, lb);
                }
            }
        }
    }
    true
}
