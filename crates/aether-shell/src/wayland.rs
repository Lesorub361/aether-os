//! Live Wayland `wlr-layer-shell` backend for Droidian (`wlroots-hwcomposer` / `phoc` / `sway`).
//! Uses pure `wl_shm` shared-memory buffers so it runs reliably across Mali-G76 libhybris
//! drivers without fragile EGL/Vulkan mismatches.

use std::fs::File;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use memmap2::MmapMut;
use tiny_skia::Pixmap;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface, wl_touch,
};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::font::FontPack;
use crate::ipc::DaemonClient;
use crate::render;
use crate::state::{HitAction, Screen, ShellState};
use crate::theme::{SCREEN_H, SCREEN_W};

struct WaylandApp {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    touch: Option<wl_touch::WlTouch>,
    surface: Option<wl_surface::WlSurface>,
    layer_surface: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,
    configured: bool,
    exit: bool,
    width: u32,
    height: u32,
    pointer_x: f32,
    pointer_y: f32,
    touch_start: Option<(f32, f32)>,
    touch_last: Option<(f32, f32)>,
    pending_tap: Option<(f32, f32)>,
    pending_swipe_up: bool,
    pending_swipe_down: bool,
    current_layer: zwlr_layer_shell_v1::Layer,
    fonts: FontPack,
    state: ShellState,
    daemon: DaemonClient,
    last_poll: Instant,
}

impl WaylandApp {
    fn render_and_commit(&mut self, qh: &QueueHandle<Self>) {
        let (Some(shm), Some(surface)) = (self.shm.as_ref(), self.surface.as_ref()) else {
            return;
        };
        let w = self.width.max(1);
        let h = self.height.max(1);
        let mut pixmap = Pixmap::new(SCREEN_W, SCREEN_H).expect("allocate shell pixmap");
        render::render_shell(&mut pixmap, &self.fonts, &mut self.state);

        let stride = (w * 4) as i32;
        let size = (stride as usize) * (h as usize);
        let tmp = tempfile_shm(size).expect("create shm buffer");
        let mut mmap = unsafe { MmapMut::map_mut(&tmp).expect("mmap shm") };

        // Nearest-neighbor scale from logical 1080×2340 to output geometry + RGBA -> ARGB8888.
        let src = pixmap.data();
        for dy in 0..h {
            let sy = (dy * SCREEN_H) / h;
            for dx in 0..w {
                let sx = (dx * SCREEN_W) / w;
                let si = ((sy * SCREEN_W + sx) * 4) as usize;
                let di = ((dy * w + dx) * 4) as usize;
                // Wayland ARGB8888 is little-endian BGRA in memory.
                mmap[di] = src[si + 2];
                mmap[di + 1] = src[si + 1];
                mmap[di + 2] = src[si];
                mmap[di + 3] = src[si + 3];
            }
        }
        let _ = mmap.flush();

        let pool = shm.create_pool(tmp.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, stride, wl_shm::Format::Argb8888, qh, ());
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        surface.commit();
        pool.destroy();
    }

    fn sync_layer_for_screen(&mut self) {
        // Home lives on Layer::Bottom so launched Linux & Waydroid apps render right on top!
        // Lock, ControlCenter, and Settings rise to Layer::Top for full overlay control.
        let desired = match self.state.screen {
            Screen::Home => zwlr_layer_shell_v1::Layer::Bottom,
            Screen::Lock | Screen::ControlCenter | Screen::Settings => {
                zwlr_layer_shell_v1::Layer::Top
            }
        };
        if desired != self.current_layer {
            if let (Some(ls), Some(surface)) = (self.layer_surface.as_ref(), self.surface.as_ref()) {
                ls.set_layer(desired);
                surface.commit();
            }
            self.current_layer = desired;
        }
    }

    fn handle_tap(&mut self, ox: f32, oy: f32) {
        let sx = (ox / self.width.max(1) as f32) * SCREEN_W as f32;
        let sy = (oy / self.height.max(1) as f32) * SCREEN_H as f32;
        let Some(action) = self.state.hit_test(sx, sy) else {
            return;
        };
        crate::apply_action(&mut self.state, &self.daemon, action);
        self.sync_layer_for_screen();
    }
}

fn tempfile_shm(size: usize) -> std::io::Result<File> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = format!("{}/aether-shm-{}", dir.trim_end_matches('/'), std::process::id());
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    file.set_len(size as u64)?;
    let _ = std::fs::remove_file(&path);
    Ok(file)
}

pub fn run_wayland(initial_screen: Screen) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("Wayland connect failed: {}", e))?;
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let display = conn.display();
    display.get_registry(&qh, ());

    let fonts = FontPack::load_system()?;
    let daemon = DaemonClient::new();
    let snapshot = daemon.fetch_snapshot_or_demo();

    let mut app = WaylandApp {
        compositor: None,
        shm: None,
        layer_shell: None,
        seat: None,
        pointer: None,
        touch: None,
        surface: None,
        layer_surface: None,
        configured: false,
        exit: false,
        width: SCREEN_W,
        height: SCREEN_H,
        pointer_x: 0.0,
        pointer_y: 0.0,
        touch_start: None,
        touch_last: None,
        pending_tap: None,
        pending_swipe_up: false,
        pending_swipe_down: false,
        current_layer: match initial_screen {
            Screen::Home => zwlr_layer_shell_v1::Layer::Bottom,
            _ => zwlr_layer_shell_v1::Layer::Top,
        },
        fonts,
        state: ShellState::new(snapshot, initial_screen),
        daemon,
        last_poll: Instant::now(),
    };

    event_queue
        .roundtrip(&mut app)
        .map_err(|e| format!("Wayland roundtrip failed: {}", e))?;

    let compositor = app
        .compositor
        .clone()
        .ok_or_else(|| "wl_compositor unavailable".to_string())?;
    let layer_shell = app
        .layer_shell
        .clone()
        .ok_or_else(|| "zwlr_layer_shell_v1 unavailable (нужен wlroots/phoc/sway)".to_string())?;

    let surface = compositor.create_surface(&qh, ());
    let initial_layer = app.current_layer;
    let layer_surface = layer_shell.get_layer_surface(
        &surface,
        None,
        initial_layer,
        "aether-shell".to_string(),
        &qh,
        (),
    );
    layer_surface.set_anchor(
        zwlr_layer_surface_v1::Anchor::Top
            | zwlr_layer_surface_v1::Anchor::Bottom
            | zwlr_layer_surface_v1::Anchor::Left
            | zwlr_layer_surface_v1::Anchor::Right,
    );
    layer_surface.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::OnDemand);
    layer_surface.set_exclusive_zone(-1);
    surface.commit();

    app.surface = Some(surface);
    app.layer_surface = Some(layer_surface);

    while !app.exit {
        event_queue
            .blocking_dispatch(&mut app)
            .map_err(|e| format!("Wayland dispatch error: {}", e))?;

        if app.pending_swipe_up {
            app.pending_swipe_up = false;
            match app.state.screen {
                Screen::Lock | Screen::ControlCenter | Screen::Settings => {
                    app.state.toast = None;
                    app.state.set_screen(Screen::Home);
                }
                Screen::Home => {
                    app.state.toast = None;
                    app.state.set_screen(Screen::ControlCenter);
                }
            }
            app.sync_layer_for_screen();
        }
        if app.pending_swipe_down {
            app.pending_swipe_down = false;
            if app.state.screen == Screen::Home {
                app.state.toast = None;
                app.state.set_screen(Screen::ControlCenter);
                app.sync_layer_for_screen();
            }
        }
        if let Some((tx, ty)) = app.pending_tap.take() {
            app.handle_tap(tx, ty);
        }

        if app.last_poll.elapsed() >= Duration::from_secs(3) {
            app.last_poll = Instant::now();
            app.state.snapshot = app.daemon.fetch_snapshot_or_demo();
            app.state.dirty = true;
        }

        if app.configured && app.state.dirty {
            app.render_and_commit(&qh);
        }
    }

    Ok(())
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandApp {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind(name, version.min(1), qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "wl_seat" => {
                    let seat: wl_seat::WlSeat = registry.bind(name, version.min(5), qh, ());
                    state.seat = Some(seat);
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for WaylandApp {
    fn event(
        state: &mut Self,
        layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                if width > 0 {
                    state.width = width;
                }
                if height > 0 {
                    state.height = height;
                }
                layer_surface.ack_configure(serial);
                state.configured = true;
                state.state.dirty = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.exit = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for WaylandApp {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_x = surface_x as f32;
                state.pointer_y = surface_y as f32;
            }
            wl_pointer::Event::Button {
                state: btn_state, ..
            } => {
                if matches!(btn_state, wayland_client::WEnum::Value(wl_pointer::ButtonState::Released)) {
                    state.pending_tap = Some((state.pointer_x, state.pointer_y));
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for WaylandApp {
    fn event(
        state: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_touch::Event::Down { x, y, .. } => {
                let pt = (x as f32, y as f32);
                state.touch_start = Some(pt);
                state.touch_last = Some(pt);
            }
            wl_touch::Event::Motion { x, y, .. } => {
                state.touch_last = Some((x as f32, y as f32));
            }
            wl_touch::Event::Up { .. } => {
                if let (Some((sx, sy)), Some((ex, ey))) = (state.touch_start.take(), state.touch_last.take()) {
                    let dy = ey - sy;
                    let dx = ex - sx;
                    let h = state.height.max(1) as f32;
                    if dy < -h * 0.10 && dy.abs() > dx.abs() * 1.4 {
                        state.pending_swipe_up = true;
                    } else if sy < h * 0.18 && dy > h * 0.10 && dy.abs() > dx.abs() * 1.4 {
                        state.pending_swipe_down = true;
                    } else if (ex - sx).hypot(ey - sy) < 40.0 {
                        state.pending_tap = Some((ex, ey));
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for WaylandApp {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for WaylandApp {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event {
            if let wayland_client::WEnum::Value(caps) = capabilities {
                if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                } else if !caps.contains(wl_seat::Capability::Pointer) {
                    if let Some(p) = state.pointer.take() {
                        p.release();
                    }
                }
                if caps.contains(wl_seat::Capability::Touch) && state.touch.is_none() {
                    state.touch = Some(seat.get_touch(qh, ()));
                } else if !caps.contains(wl_seat::Capability::Touch) {
                    if let Some(t) = state.touch.take() {
                        t.release();
                    }
                }
            }
        }
    }
}

wayland_client::delegate_noop!(WaylandApp: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(WaylandApp: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(WaylandApp: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(WaylandApp: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(WaylandApp: ignore wl_output::WlOutput);
wayland_client::delegate_noop!(WaylandApp: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);
