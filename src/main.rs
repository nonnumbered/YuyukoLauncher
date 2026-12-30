#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod launcher;
mod model;
mod theme;

use glutin::config::{ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use std::ffi::CString;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Icon, Window, WindowAttributes, WindowId};

#[derive(Debug)]
enum UserEvent {
    Repaint(Duration),
}

struct GlWindow {
    window: Window,
    gl_context: PossiblyCurrentContext,
    gl_surface: Surface<WindowSurface>,
    gl: Arc<glow::Context>,
}

impl GlWindow {
    fn new(event_loop: &ActiveEventLoop) -> Self {
        let (icon_rgba, icon_w, icon_h) = theme::build_window_icon_rgba();
        let icon = Icon::from_rgba(icon_rgba, icon_w, icon_h).ok();

        let mut win_attrs = WindowAttributes::default()
            .with_title("Yuyuko Launcher")
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size(LogicalSize::new(1260.0_f64, 820.0_f64))
            .with_min_inner_size(LogicalSize::new(860.0_f64, 560.0_f64))
            .with_visible(false);
        if let Some(ic) = icon {
            win_attrs = win_attrs.with_window_icon(Some(ic));
        }

        let template = ConfigTemplateBuilder::new()
            .with_depth_size(0)
            .with_stencil_size(0)
            .with_transparency(false);

        let (mut window, gl_config) = glutin_winit::DisplayBuilder::new()
            .with_window_attributes(Some(win_attrs.clone()))
            .build(event_loop, template, |configs| {
                // Prefer hardware-accelerated 4x MSAA (or closest <= 4) for crisp sakura vectors
                configs
                    .reduce(|best, cfg| {
                        let best_s = best.num_samples();
                        let cfg_s = cfg.num_samples();
                        let cfg_rank = if cfg_s <= 4 { cfg_s } else { 0 };
                        let best_rank = if best_s <= 4 { best_s } else { 0 };
                        if cfg_rank > best_rank { cfg } else { best }
                    })
                    .expect("no matching OpenGL pixel format")
            })
            .expect("failed to initialize OpenGL display");

        let gl_display = gl_config.display();
        let raw_window_handle = window
            .as_ref()
            .and_then(|w| w.window_handle().ok())
            .map(|h| h.as_raw());

        let context_attrs = ContextAttributesBuilder::new().build(raw_window_handle);
        let fallback_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(raw_window_handle);

        let not_current = unsafe {
            gl_display
                .create_context(&gl_config, &context_attrs)
                .or_else(|_| gl_display.create_context(&gl_config, &fallback_attrs))
                .expect("failed to create OpenGL context")
        };

        let window = window.take().unwrap_or_else(|| {
            glutin_winit::finalize_window(event_loop, win_attrs, &gl_config)
                .expect("failed to create window")
        });

        let size = window.inner_size();
        let w = NonZeroU32::new(size.width.max(1)).unwrap();
        let h = NonZeroU32::new(size.height.max(1)).unwrap();
        let surface_attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            window.window_handle().expect("window handle").as_raw(),
            w,
            h,
        );
        let gl_surface = unsafe {
            gl_display
                .create_window_surface(&gl_config, &surface_attrs)
                .expect("failed to create OpenGL window surface")
        };
        let gl_context = not_current
            .make_current(&gl_surface)
            .expect("failed to make OpenGL context current");

        let _ = gl_surface.set_swap_interval(&gl_context, SwapInterval::DontWait);

        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                let c_name = CString::new(name).expect("valid GL proc name");
                gl_display.get_proc_address(&c_name)
            })
        };

        Self {
            window,
            gl_context,
            gl_surface,
            gl: Arc::new(gl),
        }
    }

    fn resize(&self, size: PhysicalSize<u32>) {
        if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
            self.gl_surface.resize(&self.gl_context, w, h);
        }
    }

    fn swap_buffers(&self) {
        let _ = self.gl_surface.swap_buffers(&self.gl_context);
    }
}

struct Runner {
    proxy: EventLoopProxy<UserEvent>,
    gl_window: Option<GlWindow>,
    egui_ctx: Option<egui::Context>,
    egui_winit: Option<egui_winit::State>,
    painter: Option<egui_glow::Painter>,
    viewport_info: egui::ViewportInfo,
    app: Option<app::YuyukoLauncherApp>,
    next_repaint: Option<Instant>,
    shown: bool,
    modifiers: winit::keyboard::ModifiersState,
}

impl Runner {
    fn new(proxy: EventLoopProxy<UserEvent>) -> Self {
        Self {
            proxy,
            gl_window: None,
            egui_ctx: None,
            egui_winit: None,
            painter: None,
            viewport_info: Default::default(),
            app: None,
            next_repaint: None,
            shown: false,
            modifiers: Default::default(),
        }
    }

    fn schedule_repaint(&mut self, delay: Duration) {
        let now = Instant::now();
        let target = now.checked_add(delay).unwrap_or(now + Duration::from_secs(3600));
        self.next_repaint = Some(match self.next_repaint {
            Some(existing) if existing < target => existing,
            _ => target,
        });
    }

    fn render_frame(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(gl_win), Some(ctx), Some(state), Some(painter), Some(app)) = (
            self.gl_window.as_ref(),
            self.egui_ctx.as_ref(),
            self.egui_winit.as_mut(),
            self.painter.as_mut(),
            self.app.as_mut(),
        ) else {
            return;
        };

        self.next_repaint = None;

        egui_winit::update_viewport_info(&mut self.viewport_info, ctx, &gl_win.window, !self.shown);
        let mut raw_input = state.take_egui_input(&gl_win.window);
        raw_input
            .viewports
            .insert(egui::ViewportId::ROOT, self.viewport_info.clone());

        let mut app_delay: Option<Duration> = None;
        let full_output = ctx.run(raw_input, |egui_ctx| {
            app_delay = app.update(egui_ctx);
        });

        // Process viewport commands (drag, resize, minimize, maximize, close)
        let mut should_close = false;
        let mut egui_delay = Duration::MAX;
        for (_, vp_out) in full_output.viewport_output {
            egui_delay = egui_delay.min(vp_out.repaint_delay);
            if vp_out
                .commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Close))
            {
                should_close = true;
            }
            let mut actions = egui::ahash::HashSet::default();
            egui_winit::process_viewport_commands(
                ctx,
                &mut self.viewport_info,
                vp_out.commands,
                &gl_win.window,
                &mut actions,
            );
            for action in actions {
                if matches!(action, egui_winit::ActionRequested::Paste) {
                    if let Ok(text) =
                        clipboard_win::get_clipboard::<String, _>(clipboard_win::formats::Unicode)
                    {
                        state.set_clipboard_text(text);
                    }
                }
            }
        }

        // Sync copied text directly to the native Windows clipboard
        for cmd in &full_output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = cmd {
                let _ = clipboard_win::set_clipboard(clipboard_win::formats::Unicode, text);
            }
        }
        state.handle_platform_output(&gl_win.window, full_output.platform_output);

        if should_close {
            event_loop.exit();
            return;
        }

        let size = gl_win.window.inner_size();
        if size.width > 0 && size.height > 0 {
            for (id, delta) in full_output.textures_delta.set {
                painter.set_texture(id, &delta);
            }
            let primitives = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
            unsafe {
                use glow::HasContext as _;
                gl_win.gl.clear_color(0.16, 0.20, 0.36, 1.0);
                gl_win.gl.clear(glow::COLOR_BUFFER_BIT);
            }
            painter.paint_primitives(
                [size.width, size.height],
                full_output.pixels_per_point,
                &primitives,
            );
            for id in full_output.textures_delta.free {
                painter.free_texture(id);
            }
            gl_win.swap_buffers();
        }

        if !self.shown {
            gl_win.window.set_visible(true);
            gl_win.window.focus_window();
            self.shown = true;
        }

        let best_delay = match app_delay {
            Some(d) => d.min(egui_delay),
            None => egui_delay,
        };
        if best_delay < Duration::from_secs(3600) {
            self.schedule_repaint(best_delay);
        }
    }
}

impl ApplicationHandler<UserEvent> for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gl_window.is_some() {
            return;
        }
        let gl_win = GlWindow::new(event_loop);
        let painter = egui_glow::Painter::new(gl_win.gl.clone(), "", None, true)
            .expect("failed to initialize egui_glow painter");
        let egui_ctx = egui::Context::default();
        let egui_winit = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(gl_win.window.scale_factor() as f32),
            event_loop.system_theme(),
            Some(painter.max_texture_side()),
        );

        let proxy = self.proxy.clone();
        egui_ctx.set_request_repaint_callback(move |info| {
            let _ = proxy.send_event(UserEvent::Repaint(info.delay));
        });

        let app = app::YuyukoLauncherApp::new(&egui_ctx);

        self.gl_window = Some(gl_win);
        self.egui_ctx = Some(egui_ctx);
        self.egui_winit = Some(egui_winit);
        self.painter = Some(painter);
        self.app = Some(app);

        // Paint the first frame immediately before showing the window so it appears
        // instantly with zero white flash (hidden Windows HWNDs never receive WM_PAINT).
        self.render_frame(event_loop);
        if let Some(gl_win) = &self.gl_window {
            gl_win.window.request_redraw();
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            if let Some(gl_win) = &self.gl_window {
                gl_win.window.request_redraw();
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::Repaint(delay) = event;
        if delay.is_zero() {
            if let Some(gl_win) = &self.gl_window {
                gl_win.window.request_redraw();
            }
        } else {
            self.schedule_repaint(delay);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match &event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                event_loop.exit();
                return;
            }
            WindowEvent::RedrawRequested => {
                self.render_frame(event_loop);
                return;
            }
            WindowEvent::Resized(size) => {
                if let Some(gl_win) = &self.gl_window {
                    gl_win.resize(*size);
                }
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods.state();
            }
            WindowEvent::KeyboardInput { event: key_ev, .. }
                if key_ev.state == ElementState::Pressed =>
            {
                let is_paste = (self.modifiers.control_key()
                    && matches!(&key_ev.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("v")))
                    || (self.modifiers.shift_key()
                        && matches!(&key_ev.logical_key, Key::Named(NamedKey::Insert)))
                    || matches!(&key_ev.logical_key, Key::Named(NamedKey::Paste));
                if is_paste {
                    if let (Some(state), Ok(text)) = (
                        self.egui_winit.as_mut(),
                        clipboard_win::get_clipboard::<String, _>(clipboard_win::formats::Unicode),
                    ) {
                        state.set_clipboard_text(text);
                    }
                }
            }
            _ => {}
        }

        if let (Some(gl_win), Some(state)) = (self.gl_window.as_ref(), self.egui_winit.as_mut()) {
            let resp = state.on_window_event(&gl_win.window, &event);
            if resp.repaint {
                gl_win.window.request_redraw();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(target) = self.next_repaint {
            if Instant::now() >= target {
                if let Some(gl_win) = &self.gl_window {
                    gl_win.window.request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::Wait);
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(target));
            }
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(app) = self.app.as_mut() {
            app.on_exit();
        }
        if let Some(painter) = self.painter.as_mut() {
            painter.destroy();
        }
    }
}

fn main() {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("failed to create event loop");
    let proxy = event_loop.create_proxy();
    let mut runner = Runner::new(proxy);
    event_loop.run_app(&mut runner).expect("event loop error");
}
