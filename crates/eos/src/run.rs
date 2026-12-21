//! `eos run`: a full-screen layer-shell surface under phoc, redrawn only while the logo moves.

use std::time::{Duration, Instant};

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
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
    protocol::{wl_output, wl_shm, wl_surface},
};

pub fn run() -> Result<(), String> {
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
        Layer::Overlay,
        Some("eos"),
        None,
    );
    layer.set_anchor(Anchor::all());
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(0, 0);
    layer.commit();

    let mut app = Eos {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        pool: SlotPool::new(1, &shm).map_err(|e| e.to_string())?,
        shm,
        layer,
        size: (0, 0),
        scale: 1,
        layout: None,
        buffers: Vec::new(),
        start: None,
        waiting: false,
        closed: false,
    };
    while !app.closed {
        if app.waiting {
            queue
                .blocking_dispatch(&mut app)
                .map_err(|e| e.to_string())?;
            continue;
        }
        // The logo is still: sleep until the next ripple instead of drawing identical frames.
        queue
            .dispatch_pending(&mut app)
            .map_err(|e| e.to_string())?;
        queue.flush().map_err(|e| e.to_string())?;
        if let Some(start) = app.start {
            let t = start.elapsed().as_secs_f32();
            std::thread::sleep(Duration::from_secs_f32((next_motion(t) - t).max(0.0)));
            app.draw(&qh);
        } else {
            queue
                .blocking_dispatch(&mut app)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Next time (seconds) at which the frame changes, at or after `t`.
fn next_motion(t: f32) -> f32 {
    if t < 3.5 {
        3.5
    } else {
        3.5 + 4.0 * ((t - 3.5) / 4.0).ceil()
    }
}

fn is_still(t: f32) -> bool {
    eos::columns(t).iter().all(|&h| h == 1.0) && (eos::word_alpha(t) == 1.0)
}

struct Eos {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    size: (u32, u32),
    scale: i32,
    layout: Option<eos::Layout>,
    buffers: Vec<Buffer>,
    start: Option<Instant>,
    /// A frame callback is pending, so the next frame is drawn from it.
    waiting: bool,
    closed: bool,
}

impl Eos {
    fn pixels(&self) -> (usize, usize) {
        (
            self.size.0 as usize * self.scale as usize,
            self.size.1 as usize * self.scale as usize,
        )
    }

    fn resize(&mut self) {
        let (w, h) = self.pixels();
        self.layout = Some(eos::Layout::new(w, h));
        self.buffers.clear();
        self.layer.wl_surface().set_buffer_scale(self.scale);
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let Some(layout) = &self.layout else { return };
        let (w, h) = self.pixels();
        let t = self
            .start
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f32();
        let free = self
            .buffers
            .iter()
            .position(|b| b.canvas(&mut self.pool).is_some());
        let i = match free {
            Some(i) => i,
            None => {
                let (b, canvas) = self
                    .pool
                    .create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888)
                    .expect("shm buffer");
                bytemuck_cast(canvas).fill(eos::BG);
                self.buffers.push(b);
                self.buffers.len() - 1
            }
        };
        let canvas = self.buffers[i].canvas(&mut self.pool).expect("free buffer");
        // shortcut: assumes a little-endian CPU, true for every phone Eos targets
        let px: &mut [u32] = bytemuck_cast(canvas);
        eos::draw(layout, t, px, w);

        let surface = self.layer.wl_surface();
        let (rx, ry, rw, rh) = layout.region();
        surface.damage_buffer(rx as i32, ry as i32, rw as i32, rh as i32);
        self.waiting = !is_still(t);
        if self.waiting {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        }
        self.buffers[i].attach_to(surface).expect("attach");
        self.layer.commit();
    }
}

fn bytemuck_cast(b: &mut [u8]) -> &mut [u32] {
    assert_eq!(b.as_ptr().align_offset(4), 0);
    // SAFETY: shm canvases are page-aligned and a multiple of 4 bytes long; any bit pattern is a valid u32.
    unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr().cast(), b.len() / 4) }
}

impl CompositorHandler for Eos {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        f: i32,
    ) {
        if f != self.scale {
            self.scale = f;
            self.resize();
            self.draw(qh);
        }
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.waiting = false;
        self.draw(qh);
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

impl LayerShellHandler for Eos {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        if c.new_size != self.size && c.new_size.0 > 0 && c.new_size.1 > 0 {
            self.size = c.new_size;
            self.resize();
            self.draw(qh);
        }
    }
}

impl OutputHandler for Eos {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for Eos {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Eos {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

smithay_client_toolkit::delegate_dispatch2!(Eos);
delegate_registry!(Eos);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleeps_until_the_next_ripple() {
        assert_eq!(next_motion(2.0), 3.5);
        assert_eq!(next_motion(5.0), 7.5);
        assert!(is_still(3.0) && !is_still(4.0) && !is_still(0.5));
    }
}
