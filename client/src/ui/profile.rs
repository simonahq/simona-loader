use super::theme;
use crate::{
    api::{open_external_url, portal_full_url},
    app::App,
};
use imgui::Ui;
use loader_api::ClientRoute;
use simona_ui::style::icons::IconKind;
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::ui_settings;
use simona_ui::wrapper::layout::{Alignment, Insets, Placement, Rect};

pub(crate) fn draw_profile(ui: &Ui, app: &mut App, width: f32) {
    let t = theme();
    let m = UiMetrics::default();
    let line_h = ui.text_line_height();
    let line_gap = m.half_padding();
    let pad_x = m.medium_padding();
    let pad_y = m.medium_padding();
    let text_block_h = line_h * 3.0 + line_gap * 2.0;
    let card_h = (text_block_h + pad_y * 2.0).max(m.card_height_with_sub * m.scale);
    let card_rounding = m.rounding_for(m.row_h(), false);

    let pos = ui.cursor_screen_pos();
    let card_rect = Rect::new(pos[0], pos[1], width, card_h);
    let inner_rect = card_rect.inset(Insets::xy(pad_x, 0.0));

    let avatar_d = (card_h * 0.48).clamp(32.0 * m.scale, 44.0 * m.scale);
    let avatar_r = avatar_d * 0.5;
    let avatar_rect = Placement::inside(inner_rect, [avatar_d, avatar_d])
        .align(Alignment::CenterLeft)
        .resolve();
    let avatar_center = avatar_rect.center();

    let initial = app
        .nick
        .chars()
        .next()
        .unwrap_or('?')
        .to_ascii_uppercase()
        .to_string();
    let init_size = ui.calc_text_size(&initial);
    let init_pos = Placement::inside(avatar_rect, init_size)
        .align(Alignment::Center)
        .resolve()
        .min();

    let text_x = avatar_rect.max()[0] + pad_x;
    let text_top = card_rect.y + (card_rect.h - text_block_h) * 0.5;

    {
        let dl = ui.get_window_draw_list();
        dl.add_rect(card_rect.min(), card_rect.max(), t.surface_container)
            .filled(true)
            .rounding(card_rounding)
            .build();
        dl.add_rect(card_rect.min(), card_rect.max(), t.outline_variant)
            .rounding(card_rounding)
            .build();

        dl.add_circle(avatar_center, avatar_r, t.primary)
            .filled(true)
            .build();
        dl.add_text(init_pos, t.on_primary, &initial);

        dl.add_text([text_x, text_top], t.on_surface, &app.nick);
        dl.add_text(
            [text_x, text_top + line_h + line_gap],
            t.primary,
            format!("{} access", app.session.role.to_uppercase()),
        );
        dl.add_text(
            [text_x, text_top + (line_h + line_gap) * 2.0],
            t.on_surface_variant,
            format!("v{}", env!("CARGO_PKG_VERSION")),
        );
    }

    ui.set_cursor_screen_pos([card_rect.x, card_rect.max()[1] + m.medium_padding()]);

    let portal_url = app
        .session
        .portal_path
        .as_deref()
        .and_then(portal_full_url);
    if ui_settings::draw_button_row(
        ui,
        "##open_portal",
        "Profile page",
        Some("Open your read-only account & launch stats in browser"),
        "Open",
        Some(IconKind::World),
        portal_url.is_none(),
        &mut app.portal_btn_anim,
        true,
    ) && let Some(url) = portal_url
        && !open_external_url(&url)
    {
        ui.set_clipboard_text(url);
        app.notifications.info("Profile URL copied to clipboard");
    }

    let checking = app.update_rx.is_some();
    if ui_settings::draw_button_row(
        ui,
        "##check_upd",
        "Updates",
        Some("Check for a newer client release"),
        if checking { "Checking..." } else { "Check" },
        Some(IconKind::Refresh),
        checking,
        &mut app.check_update_btn_anim,
        true,
    ) && !checking
    {
        app.start_update_check();
    }

    if ui_settings::draw_button_row(
        ui,
        "##sign_out",
        "Session",
        Some("Sign out on this device"),
        "Sign out",
        Some(IconKind::Lock),
        false,
        &mut app.logout_btn_anim,
        false,
    ) {
        app.send(ClientRoute::Logout);
    }
}
