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

/// Sets the window size; Slint lays the screen out again on the next render.
pub fn resize(window: &MinimalSoftwareWindow, width: u32, height: u32) {
    window.set_size(PhysicalSize::new(width, height));
    window.request_redraw();
}

/// The placeholder screen showing `time`, drawn once at `width` x `height`.
pub fn still(width: usize, height: usize, time: &str) -> Vec<Argb> {
    let window = install();
    resize(&window, width as u32, height as u32);
    let ui = Ra::new().expect("Ra screen");
    ui.set_time(time.into());
    ui.show().expect("show");
    let mut frame = vec![Argb(0xff00_0000); width * height];
    render(&window, &mut frame, width);
    frame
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
