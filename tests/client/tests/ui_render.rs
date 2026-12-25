mod common;

use loader::api::CatalogItem;
use loader::app::{App, Page};
use loader::screens;
use simona_ui::style::metrics::{load_default_fonts, set_ui_scale};

#[test]
fn renders_auth_and_main_frames_without_panic() {
    let mut ctx = imgui::Context::create();
    ctx.set_ini_filename(None);
    set_ui_scale(1.0);
    let fonts = load_default_fonts(&mut ctx, 1.0);
    screens::theme().apply(ctx.style_mut());
    ctx.io_mut().display_size = [760.0, 600.0];
    ctx.io_mut().delta_time = 1.0 / 60.0;
    ctx.fonts().build_rgba32_texture();

    let mut app = App::new(common::noop_wake());

    // Auth (login + register) across multiple frames
    for register in [false, true] {
        app.register = register;
        for _ in 0..3 {
            let ui = ctx.frame();
            let _ = screens::render(ui, &mut app, Some(&fonts));
            let _ = ctx.render();
        }
    }

    // Main (all 4 pages with mock products & scripts across multiple frames)
    app.session.token = "test-token".into();
    app.session.role = "curtain".into();
    app.session.portal_path = Some("/u/eva/0123456789abcdef01234567".into());
    app.nick = "eva".into();
    app.session.items.insert(
        "prod-1".into(),
        CatalogItem {
            title: "Mock Binary".into(),
            available: true,
            has_scripts: true,
        },
    );
    app.session.items.insert(
        "hub-1".into(),
        CatalogItem {
            title: "Script Hub".into(),
            available: false,
            has_scripts: true,
        },
    );

    let pages = [Page::Products, Page::Scripts, Page::Profile, Page::Settings];
    for compact in [false, true] {
        app.compact = compact;
        for page in pages {
            app.page = page;
            for _ in 0..3 {
                let ui = ctx.frame();
                let _ = screens::render(ui, &mut app, Some(&fonts));
                let _ = ctx.render();
            }
        }
    }
}
