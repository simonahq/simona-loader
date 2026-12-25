#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use glium::Surface;
use imgui::Context;
use imgui_glium_renderer::Renderer;
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use loader::{
    app::App,
    screens::{self, AUTH_SIZE},
    updater,
};
use loader_api::protection;
use simona_ui::style::colors::SimonaTheme;
use simona_ui::style::metrics::{load_default_fonts, set_ui_scale};
use simona_ui::wrapper::controllers::TitlebarAction;
use std::sync::Arc;
use std::time::Instant;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Event, WindowEvent};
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
    imgui.set_ini_filename(None);
    simona_ui::backend::clipboard::install(&mut imgui);

    let mut platform = WinitPlatform::init(&mut imgui);
    platform.attach_window(imgui.io_mut(), &window, HiDpiMode::Default);

    set_ui_scale(1.0);
    let fonts = load_default_fonts(&mut imgui, 1.0);

    let mut app = App::new(wake);
    let mut applied_accent = app.accent_rgb;
    SimonaTheme::matte_dark()
        .with_accent(applied_accent)
        .apply(imgui.style_mut());

    let mut renderer = Renderer::init(&mut imgui, &display).expect("Failed to init renderer");
    if let Some(atlas) = simona_ui::backend::svg::IconAtlas::build_builtin(64) {
        let raw = glium::texture::RawImage2d::from_raw_rgba(
            atlas.image.rgba.clone(),
            (atlas.image.width, atlas.image.height),
        );
        let gl_tex = glium::texture::Texture2d::new(&display, raw).expect("icon atlas texture");
        let tex_id = renderer.textures().insert(imgui_glium_renderer::Texture {
            texture: std::rc::Rc::new(gl_tex),
            sampler: glium::uniforms::SamplerBehavior::default(),
        });
        simona_ui::style::icons::register_atlas(tex_id, &atlas);
    }
    let mut last_frame = Instant::now();

    app.start_update_check();
    app.try_auto_login();

    let _ = event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + std::time::Duration::from_millis(16),
        ));
        match event {
            Event::UserEvent(()) => {
                window.request_redraw();
            }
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
                let ui = imgui.frame();
                let action = screens::render(ui, &mut app, Some(&fonts));
                match action {
                    TitlebarAction::Drag => {
                        let _ = window.drag_window();
                    }
                    TitlebarAction::Minimize => {
                        window.set_minimized(true);
                    }
                    TitlebarAction::Maximize => {
                        window.set_maximized(!window.is_maximized());
                    }
                    TitlebarAction::Close => {
                        elwt.exit();
                    }
                    TitlebarAction::None => {}
                }

                let mut target = display.draw();
                let bg = screens::theme().surface;
                target.clear_color(bg[0], bg[1], bg[2], 1.0);
                platform.prepare_render(ui, &window);
                let draw_data = imgui.render();
                renderer
                    .render(&mut target, draw_data)
                    .expect("Rendering failed");
                target.finish().expect("Failed to swap buffers");
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(new_size),
                ..
            } => {
                if new_size.width > 0 && new_size.height > 0 {
                    display.resize((new_size.width, new_size.height));
                    let scale = window.scale_factor() as f32;
                    imgui.io_mut().display_size = [
                        new_size.width as f32 / scale,
                        new_size.height as f32 / scale,
                    ];
                    imgui.io_mut().display_framebuffer_scale = [scale, scale];
                }
                platform.handle_event(imgui.io_mut(), &window, &event);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                elwt.exit();
            }
            Event::WindowEvent {
                window_id,
                event:
                    WindowEvent::KeyboardInput {
                        device_id,
                        mut event,
                        is_synthetic,
                    },
            } => {
                let pressed = event.state == ElementState::Pressed;
                if simona_ui::backend::input::should_suppress_text(!pressed, event.text.as_deref())
                {
                    event.text = None;
                }
                let phys_name = match event.physical_key {
                    winit::keyboard::PhysicalKey::Code(code) => Some(format!("{code:?}")),
                    winit::keyboard::PhysicalKey::Unidentified(_) => None,
                };
                let sanitized: Event<()> = Event::WindowEvent {
                    window_id,
                    event: WindowEvent::KeyboardInput {
                        device_id,
                        event,
                        is_synthetic,
                    },
                };
                platform.handle_event(imgui.io_mut(), &window, &sanitized);
                if let Some(name) = phys_name {
                    simona_ui::backend::input::feed_physical_key(imgui.io_mut(), &name, pressed);
                }
            }
            event => {
                platform.handle_event(imgui.io_mut(), &window, &event);
            }
        }
    });
}
