//! `ra run`: Slint's window on a full-screen layer-shell surface under phoc, with touch input.

use std::cell::RefCell;
use std::os::fd::AsRawFd;
use std::rc::Rc;
use std::time::Duration;

use ra::{Argb, Touch};
use slint::ComponentHandle;
use slint::platform::WindowEvent;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{Capability, SeatHandler, SeatState, touch::TouchHandler},
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_seat, wl_shm, wl_surface, wl_touch},
};

/// UTC time in ISO 8601, for action messages.
pub fn now() -> String {
    // SAFETY: time(NULL) and gmtime_r with a zeroed tm are always valid calls.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&now, &mut tm);
        tm
    };
    format!(
        "{}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

/// Local time as HH:MM, from the TZ variable or /etc/localtime.
pub fn clock() -> String {
    // SAFETY: time(NULL) and localtime_r with a zeroed tm are always valid calls.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm
    };
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}

/// Reads an A2UI stream file, reporting bad lines on stderr. No file: no surface.
pub fn open(path: Option<&str>) -> Result<(a2ui::Surfaces, Option<String>), String> {
    let Some(path) = path else {
        return Ok((a2ui::Surfaces::default(), None));
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let (surfaces, shown, errors) = ra::load(&text);
    for e in errors {
        eprintln!("ra: {path}: {e}");
    }
    Ok((surfaces, shown))
}

pub fn run(surface: Option<&str>) -> Result<(), String> {
    let window = ra::install();
    let ui = ra::Ra::new().map_err(|e| e.to_string())?;
    ui.set_time(clock().into());
    let (surfaces, shown) = open(surface)?;
    let state = Rc::new(RefCell::new((surfaces, shown.unwrap_or_default())));
    let redraw = {
        let (state, weak) = (state.clone(), ui.as_weak());
        move || {
            let (surfaces, id) = &*state.borrow();
            let view = surfaces
                .get(id)
                .map(a2ui::Surface::view)
                .unwrap_or_default();
            if let Some(ui) = weak.upgrade()
                && !ra::refresh(&ui.get_blocks(), &view)
            {
                ui.set_blocks(ra::blocks(&view));
            }
        }
    };
    redraw();
    {
        let state = state.clone();
        // shortcut: prints the action for a tap; send it to the assistant through Apis once
        // Thoth takes surfaces
        ui.on_tapped(move |id, scope| {
            let (surfaces, sid) = &*state.borrow();
            if let Some(a) = surfaces
                .get(sid)
                .and_then(|s| s.action(&id, &scope, &now()))
            {
                println!("{a}");
            }
        });
    }
    let input = move |id: &str, scope: &str, v: serde_json::Value| {
        let (surfaces, sid) = &mut *state.borrow_mut();
        if let Some(s) = surfaces.get_mut(sid) {
            s.input(id, scope, v);
        }
    };
    let input = Rc::new(input);
    let redraw = Rc::new(redraw);
    {
        let (input, redraw) = (input.clone(), redraw.clone());
        ui.on_toggled(move |id, scope, on| {
            input(&id, &scope, serde_json::Value::Bool(on));
            redraw();
        });
    }
    ui.on_slid(move |id, scope, v| {
        input(&id, &scope, serde_json::json!(v));
        redraw();
    });
    ui.show().map_err(|e| e.to_string())?;
    let tick = slint::Timer::default();
    let weak = ui.as_weak();
    // Setting the same text again draws nothing, so a 1 s tick redraws once a minute.
    tick.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(1),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_time(clock().into());
            }
        },
    );

    let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland compositor: {e}"))?;
    let (globals, mut queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let compositor =
        CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor: {e}"))?;
    let shell = LayerShell::bind(&globals, &qh).map_err(|e| format!("layer shell: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm: {e}"))?;
    let layer = shell.create_layer_surface(
        &qh,
        compositor.create_surface(&qh),
        Layer::Top,
        Some("ra"),
        None,
    );
    layer.set_anchor(Anchor::all());
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(0, 0);
    layer.commit();

    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        seats: SeatState::new(&globals, &qh),
        pool: SlotPool::new(1, &shm).map_err(|e| e.to_string())?,
        shm,
        layer,
        window,
        size: (0, 0),
        frame: Vec::new(),
        buffers: Vec::new(),
        touch: Touch::default(),
        wl_touch: None,
        waiting: false,
        ready: false,
        closed: false,
        stale: ra::Stale::default(),
        resample: ra::Resample::default(),
        raw: (0.0, 0.0),
        sent: (f32::NAN, f32::NAN),
    };
    while !app.closed {
        slint::platform::update_timers_and_animations();
        if !app.waiting {
            app.draw(&qh);
        }
        queue
            .dispatch_pending(&mut app)
            .map_err(|e| e.to_string())?;
        queue.flush().map_err(|e| e.to_string())?;
        // While a frame callback is pending, the compositor wakes us; otherwise sleep until the
        // next Slint timer or the next Wayland event.
        let timeout = if app.waiting {
            None
        } else {
            slint::platform::duration_until_next_timer_update()
        };
        if let Some(guard) = queue.prepare_read()
            && wait_readable(guard.connection_fd().as_raw_fd(), timeout)
        {
            guard.read().map_err(|e| e.to_string())?;
        }
        queue
            .dispatch_pending(&mut app)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn wait_readable(fd: i32, timeout: Option<Duration>) -> bool {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = timeout.map_or(-1, |d| d.as_millis().min(i32::MAX as u128) as i32);
    // SAFETY: one valid pollfd for the length of the call.
    unsafe { libc::poll(&mut pfd, 1, ms) > 0 }
}

struct App {
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    window: Rc<MinimalSoftwareWindow>,
    size: (u32, u32),
    /// Slint's own copy of the screen; it redraws only what changed.
    frame: Vec<Argb>,
    buffers: Vec<Buffer>,
    touch: Touch,
    wl_touch: Option<wl_touch::WlTouch>,
    /// A frame callback is pending: the next frame waits for it.
    waiting: bool,
    /// The first frame is on screen and systemd was told.
    ready: bool,
    closed: bool,
    stale: ra::Stale,
    resample: ra::Resample,
    /// The finger's last reported point.
    raw: (f32, f32),
    /// The last resampled point given to Slint.
    sent: (f32, f32),
}

/// CLOCK_MONOTONIC in ms, the clock of Wayland input event times.
fn mono_ms() -> f64 {
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: a valid timespec for the length of the call.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as f64 * 1000.0 + ts.tv_nsec as f64 / 1e6
}

/// A Wayland event time (ms, wraps every 49 days) on the mono_ms() scale.
fn since_boot(time: u32) -> f64 {
    let now = mono_ms();
    now - f64::from((now as u64 as u32).wrapping_sub(time))
}

impl App {
    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        if w == 0 {
            return;
        }
        let free = self
            .buffers
            .iter()
            .position(|b| b.canvas(&mut self.pool).is_some());
        let i = match free {
            Some(i) => i,
            None if self.buffers.len() < 2 => {
                let (b, _) = self
                    .pool
                    .create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888)
                    .expect("shm buffer");
                self.buffers.push(b);
                self.stale.add_buffer(h)
            }
            // both buffers are on screen; the compositor's release event brings us back
            None => return,
        };
        // 5 ms behind now, so the point falls between two samples and steps stay even
        if let Some((px, py)) = self.resample.at(mono_ms() - 5.0)
            && self.sent != (px, py)
        {
            self.sent = (px, py);
            self.send(vec![WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(px, py),
            }]);
        }
        let Some((x, y, dw, dh)) = ra::render(&self.window, &mut self.frame, w) else {
            return;
        };
        self.stale
            .damage(y.max(0) as usize..(y + dh).clamp(0, h as i32) as usize);
        let canvas = self.buffers[i].canvas(&mut self.pool).expect("free buffer");
        // a full-frame copy took 4 to 13 ms on the F13 and made drags miss the next vblank
        ra::copy_rows(canvas, &self.frame, w, self.stale.take(i));
        let surface = self.layer.wl_surface();
        surface.damage_buffer(x, y, dw, dh);
        // Draw at the compositor's pace: commits faster than the panel queue up in phoc and a
        // finger drag lags behind. Events keep reaching Slint; the next frame shows them all.
        self.waiting = true;
        surface.frame(qh, FrameCallbackData(surface.clone()));
        self.buffers[i].attach_to(surface).expect("attach");
        self.layer.commit();
        if !self.ready {
            self.ready = true;
            // systemd may now let Eos go (hand-over.sh)
            if let Err(e) = ra::notify_ready(std::env::var_os("NOTIFY_SOCKET").as_deref()) {
                eprintln!("ra: telling systemd it is ready: {e}");
            }
        }
    }

    fn send(&self, events: Vec<WindowEvent>) {
        for e in events {
            if let Err(err) = self.window.dispatch_event_with_result(e) {
                eprintln!("ra: event: {err}");
            }
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (w, h) = c.new_size;
        if (w, h) != self.size && w > 0 && h > 0 {
            self.size = (w, h);
            self.buffers.clear();
            self.stale.clear();
            self.frame = vec![Argb(0xff00_0000); w as usize * h as usize];
            ra::resize(&self.window, w, h);
        }
    }
}

impl TouchHandler for App {
    fn down(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        time: u32,
        _: wl_surface::WlSurface,
        id: i32,
        p: (f64, f64),
    ) {
        let e = self.touch.down(id, p.0 as f32, p.1 as f32);
        if !e.is_empty() {
            self.resample.clear();
            self.resample.push(since_boot(time), p.0 as f32, p.1 as f32);
            self.raw = (p.0 as f32, p.1 as f32);
        }
        self.send(e);
    }

    fn up(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        _: u32,
        id: i32,
    ) {
        let e = self.touch.up(id);
        if !e.is_empty() {
            // the release lands where the finger left, not at the last resampled point
            let (x, y) = self.raw;
            self.send(vec![WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(x, y),
            }]);
            self.resample.clear();
        }
        self.send(e);
    }

    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        time: u32,
        id: i32,
        p: (f64, f64),
    ) {
        // the pointer moves once per frame, in draw(), at a resampled point
        if !self.touch.motion(id, p.0 as f32, p.1 as f32).is_empty() {
            self.resample.push(since_boot(time), p.0 as f32, p.1 as f32);
            self.raw = (p.0 as f32, p.1 as f32);
        }
    }

    fn shape(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
        _: f64,
    ) {
    }

    fn orientation(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
    ) {
    }

    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch) {
        self.resample.clear();
        let e = self.touch.cancel();
        self.send(e);
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        c: Capability,
    ) {
        if c == Capability::Touch && self.wl_touch.is_none() {
            self.wl_touch = self.seats.get_touch(qh, &seat).ok();
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        c: Capability,
    ) {
        if c == Capability::Touch {
            if let Some(t) = self.wl_touch.take() {
                t.release();
            }
            let e = self.touch.cancel();
            self.send(e);
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.waiting = false;
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(App);
delegate_registry!(App);
