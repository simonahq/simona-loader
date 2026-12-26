#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use glium::Surface;
use imgui::Context;
use imgui_glium_renderer::Renderer;
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use loader::{
    app::App,
    ui::{self, AUTH_SIZE},
    updater,
};
use loader_api::protection;
use simona_ui::backend::glium_support::upload_builtin_icon_atlas;
use simona_ui::backend::input::InputHandler;
use simona_ui::style::colors::SimonaTheme;
use std::sync::Arc;
use std::time::Instant;
use winit::dpi::LogicalSize;
use winit::event::{Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoopBuilder};

fn main() {
    protection::harden_process();
    if protection::debugger_present() {
        std::process::exit(1);
    }
    updater::cleanup_old_binary();

    let event_loop = EventLoopBuilder::<()>::with_user_event()
        .build()
        .expect("Failed to create event loop");
    let proxy = event_loop.create_proxy();
    let wake = Arc::new(move || {
        let _ = proxy.send_event(());
    });

    let window_builder = winit::window::WindowBuilder::new()
        .with_title("Loader")
        .with_decorations(false)
        .with_resizable(true)
        .with_inner_size(LogicalSize::new(AUTH_SIZE.0, AUTH_SIZE.1));

    let (window, display) = glium::backend::glutin::SimpleWindowBuilder::new()
        .set_window_builder(window_builder)
        .build(&event_loop);

    let mut imgui = Context::create();
    let mut platform = WinitPlatform::init(&mut imgui);
    platform.attach_window(imgui.io_mut(), &window, HiDpiMode::Default);

    let mut app = App::new(wake);
    let mut applied_accent = app.accent_rgb;
    let fonts = simona_ui::init_context(
        &mut imgui,
        1.0,
        SimonaTheme::matte_dark().with_accent(applied_accent),
    );

    let mut renderer = Renderer::init(&mut imgui, &display).expect("Failed to init renderer");
    let _ = upload_builtin_icon_atlas(&display, &mut renderer, 64);

    let mut input = InputHandler::new();
    let mut last_frame = Instant::now();

    app.start_update_check();
    app.try_auto_login();

    let _ = event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + std::time::Duration::from_millis(16),
        ));
        match event {
            Event::UserEvent(()) => window.request_redraw(),
            Event::NewEvents(_) => {
                let now = Instant::now();
                imgui.io_mut().update_delta_time(now - last_frame);
                last_frame = now;
            }
            Event::AboutToWait => {
                if let Some((w, h)) = app.pending_resize.take() {
                    let _ = window.request_inner_size(LogicalSize::new(w, h));
                }
                platform
                    .prepare_frame(imgui.io_mut(), &window)
                    .expect("Failed to prepare frame");
                window.request_redraw();
            }
            Event::WindowEvent {
                event: WindowEvent::RedrawRequested,
                ..
            } => {
                if app.accent_rgb != applied_accent {
                    applied_accent = app.accent_rgb;
                    SimonaTheme::matte_dark()
                        .with_accent(applied_accent)
                        .apply(imgui.style_mut());
                }
                let ui_ctx = imgui.frame();
                let action = ui::render(ui_ctx, &mut app, Some(&fonts));
                if action.apply_to_winit(&window) {
                    elwt.exit();
                }

                let mut target = display.draw();
                let bg = ui::theme().surface;
                target.clear_color(bg[0], bg[1], bg[2], 1.0);
                platform.prepare_render(ui_ctx, &window);
                let draw_data = imgui.render();
                renderer
                    .render(&mut target, draw_data)
                    .expect("Rendering failed");
                target.finish().expect("Failed to swap buffers");
            }
            other => {
                let out = input.handle_winit_event(imgui.io_mut(), &window, &mut platform, &other);
                if let Some((w, h)) = out.resized {
                    display.resize((w, h));
                }
                if out.close_requested {
                    elwt.exit();
                }
            }
        }
    });
}
