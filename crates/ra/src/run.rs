//! `ra run`: Slint's window on a full-screen layer-shell surface under phoc, with touch input.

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

pub fn run() -> Result<(), String> {
    let window = ra::install();
    let ui = ra::Ra::new().map_err(|e| e.to_string())?;
    ui.set_time(clock().into());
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
        shown: None,
        flush: false,
        ready: false,
        closed: false,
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
    /// A frame callback is pending: an animation runs and the next frame waits for it.
    waiting: bool,
    /// The buffer last attached, and whether it still needs a second commit to reach the screen.
    shown: Option<usize>,
    flush: bool,
    /// The first frame is on screen and systemd was told.
    ready: bool,
    closed: bool,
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
                self.buffers.len() - 1
            }
            // both buffers are on screen; the compositor's release event brings us back
            None => return,
        };
        let Some((x, y, dw, dh)) = ra::render(&self.window, &mut self.frame, w) else {
            return;
        };
        let canvas = self.buffers[i].canvas(&mut self.pool).expect("free buffer");
        // shortcut: copies the whole frame (about 4 ms on the F13) because a free buffer may be two
        // frames old; track buffer age and copy only changed rows if scrolling needs the time.
        canvas.copy_from_slice(as_bytes(&self.frame));
        let surface = self.layer.wl_surface();
        surface.damage_buffer(x, y, dw, dh);
        self.waiting = self.window.has_active_animations();
        surface.frame(qh, FrameCallbackData(surface.clone()));
        self.buffers[i].attach_to(surface).expect("attach");
        self.layer.commit();
        self.shown = Some(i);
        self.flush = true;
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

fn as_bytes(frame: &[Argb]) -> &[u8] {
    // SAFETY: Argb is a transparent u32, so the slice is frame.len() * 4 initialised bytes.
    // shortcut: assumes a little-endian CPU, true for every phone Ra targets
    unsafe { std::slice::from_raw_parts(frame.as_ptr().cast(), frame.len() * 4) }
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
        _: u32,
        _: wl_surface::WlSurface,
        id: i32,
        p: (f64, f64),
    ) {
        let e = self.touch.down(id, p.0 as f32, p.1 as f32);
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
        self.send(e);
    }

    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        id: i32,
        p: (f64, f64),
    ) {
        let e = self.touch.motion(id, p.0 as f32, p.1 as f32);
        self.send(e);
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
        if self.flush && !self.window.has_active_animations() {
            self.flush = false;
            if let Some(i) = self.shown {
                let surface = self.layer.wl_surface();
                surface.damage_buffer(0, 0, 1, 1);
                self.buffers[i].attach_to(surface).expect("attach");
                self.layer.commit();
            }
        }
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
