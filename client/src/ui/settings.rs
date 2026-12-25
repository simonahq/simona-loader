use super::theme;
use crate::app::App;
use imgui::Ui;
use simona_ui::style::colors::{ACCENT_PRESETS, DEFAULT_ACCENT_RGB};
use simona_ui::style::icons::IconKind;
use simona_ui::style::metrics::{FontSet, UiMetrics};
use simona_ui::style::ui_divider;
use simona_ui::style::ui_settings;
use simona_ui::wrapper::layout::{Alignment, Placement, Rect};

pub(crate) fn draw_settings(ui: &Ui, app: &mut App, fonts: Option<&FontSet>) {
    let t = theme();
    let m = UiMetrics::default();

    if let Some(new_rgb) =
        ui_settings::draw_accent_picker(ui, app.accent_rgb, &ACCENT_PRESETS, &mut app.accent_picker)
    {
        app.set_accent_rgb(new_rgb);
    }

    ui_divider::draw(ui);

    if ui_settings::draw_button_row(
        ui,
        "##reset_accent",
        "Reset accent",
        Some("Restore the default accent colour"),
        "Reset",
        Some(IconKind::Refresh),
        app.accent_rgb == DEFAULT_ACCENT_RGB,
        &mut app.reset_accent_btn_anim,
        true,
    ) {
        app.set_accent_rgb(DEFAULT_ACCENT_RGB);
    }

    if ui_settings::draw_toggle_row(
        ui,
        "##compact_toggle",
        "Compact layout",
        Some("Use denser product cards in the catalog"),
        &mut app.compact,
        &mut app.compact_anim,
        true,
    ) {
        app.save_prefs();
    }

    let checking = app.update_rx.is_some();
    if ui_settings::draw_button_row(
        ui,
        "##settings_check_upd",
        "Updates",
        Some("Check for a newer release"),
        if checking { "Checking..." } else { "Check now" },
        Some(IconKind::Refresh),
        checking,
        &mut app.settings_update_btn_anim,
        true,
    ) && !checking
    {
        app.start_update_check();
    }

    let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    let ver_size = {
        let _mono = fonts.map(|f| f.push_mono(ui));
        ui.calc_text_size(&ver)
    };
    let line_h = ui.text_line_height();
    ui_settings::draw_setting_row(
        ui,
        "Client version",
        Some("Installed build"),
        ver_size[0].max(m.row_h()),
        line_h,
        false,
        |ui, w| {
            let _mono = fonts.map(|f| f.push_mono(ui));
            let cur = ui.cursor_pos();
            let slot = Rect::new(cur[0], cur[1], w, line_h);
            let placed = Placement::inside(slot, ver_size)
                .align(Alignment::CenterRight)
                .resolve();
            placed.apply_cursor(ui);
            ui.text_colored(t.on_surface_variant, &ver);
        },
    );
}
