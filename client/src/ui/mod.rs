mod auth;
mod modals;
mod products;
mod profile;
mod settings;

use crate::app::{App, Page};
use imgui::{Condition, StyleColor, StyleVar, Ui, WindowFlags};
use simona_ui::style::colors::{SimonaTheme, active_theme};
use simona_ui::style::logo;
use simona_ui::style::metrics::{FontSet, UiMetrics};
use simona_ui::style::ui_button::{ButtonSpec, ContentAlign, draw_button};
use simona_ui::wrapper::controllers::TitlebarAction;
use simona_ui::wrapper::layout::{Alignment, Insets, Placement, Rect};

pub const AUTH_SIZE: (f32, f32) = (380.0, 512.0);
pub const MAIN_SIZE: (f32, f32) = (760.0, 600.0);
pub const UI_SCALES: &[f32] = &[0.9, 1.0, 1.15, 1.25];

pub fn theme() -> SimonaTheme {
    active_theme()
}

fn page_from_index(idx: usize) -> Page {
    match idx {
        0 => Page::Products,
        1 => Page::Scripts,
        2 => Page::Profile,
        _ => Page::Settings,
    }
}

fn index_from_page(page: Page) -> usize {
    match page {
        Page::Products => 0,
        Page::Scripts => 1,
        Page::Profile => 2,
        Page::Settings => 3,
    }
}

pub(crate) fn titlebar_height(m: &UiMetrics) -> f32 {
    m.row_h() + m.padding()
}

/// Computes the exact button width needed to fit `label` and optional icon with `ui_button` padding.
pub(crate) fn button_width(
    ui: &Ui,
    label: &str,
    has_icon: bool,
    btn_h: f32,
    m: &UiMetrics,
) -> f32 {
    let text_w = if label.is_empty() {
        0.0
    } else {
        ui.calc_text_size(label)[0]
    };
    let icon_s = if has_icon {
        (btn_h * 0.44).clamp(12.0 * m.scale, 18.0 * m.scale)
    } else {
        0.0
    };
    let gap = if has_icon && !label.is_empty() {
        m.padding() * 1.1
    } else {
        0.0
    };
    let pad = btn_h * m.content_padding_factor * 1.4;
    (text_w + icon_s + gap + pad * 2.0).ceil()
}

pub(crate) fn draw_input(
    ui: &Ui,
    id: &str,
    label: &str,
    value: &mut String,
    secret: bool,
    hint: &str,
    width: f32,
) {
    let t = theme();
    let m = UiMetrics::default();
    if !label.is_empty() {
        ui.text_colored(t.on_surface_variant, label);
        ui.dummy([0.0, m.half_padding() * 0.5]);
    }
    let _pw = ui.push_item_width(width);
    let _bg = ui.push_style_color(StyleColor::FrameBg, t.surface_container_lowest);
    let _border = ui.push_style_color(StyleColor::Border, t.outline_variant);
    let _bs = ui.push_style_var(StyleVar::FrameBorderSize(1.0));
    let _pad = ui.push_style_var(StyleVar::FramePadding([m.medium_padding(), m.padding()]));
    let _round = ui.push_style_var(StyleVar::FrameRounding(m.rounding_for(m.row_h(), false)));
    ui.input_text(id, value)
        .hint(hint)
        .password(secret)
        .build();
}

pub fn render(ui: &Ui, app: &mut App, fonts: Option<&FontSet>) -> TitlebarAction {
    app.receive();

    // Route transient status messages to simona-ui NotificationManager toasts.
    if !app.error.is_empty() {
        let msg = std::mem::take(&mut app.error);
        app.notifications.error(msg);
    }
    if !app.notice.is_empty() {
        let msg = std::mem::take(&mut app.notice);
        app.notifications.success(msg);
    }

    let display = ui.io().display_size;
    let t = theme();
    let m = UiMetrics::default();
    let mut tb_action = TitlebarAction::None;

    let flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::NO_RESIZE
        | WindowFlags::NO_MOVE
        | WindowFlags::NO_COLLAPSE
        | WindowFlags::NO_SAVED_SETTINGS
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_SCROLL_WITH_MOUSE;

    let _bg = ui.push_style_color(StyleColor::WindowBg, t.surface);
    let _pad = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
    let _round = ui.push_style_var(StyleVar::WindowRounding(0.0));
    let _bs = ui.push_style_var(StyleVar::WindowBorderSize(1.0));
    let _bc = ui.push_style_color(StyleColor::Border, t.outline_variant);

    ui.window("##loader_root")
        .flags(flags)
        .position([0.0, 0.0], Condition::Always)
        .size(display, Condition::Always)
        .build(|| {
            let signed_in = app.signed_in();
            let title = if signed_in { "Loader" } else { "Auth" };
            tb_action = draw_titlebar(ui, app, fonts, title, display[0]);

            let bar_h = titlebar_height(&m);
            let content_h = (display[1] - bar_h).max(m.row_h() * 3.0);
            if signed_in {
                app.main_fade.set_target(1.0);
                let alpha = app.main_fade.update(ui.io().delta_time);
                let _a = ui.push_style_var(StyleVar::Alpha(alpha.clamp(0.05, 1.0)));
                draw_main(ui, app, fonts, display[0], content_h);
            } else {
                app.auth_fade.set_target(1.0);
                let alpha = app.auth_fade.update(ui.io().delta_time);
                let _a = ui.push_style_var(StyleVar::Alpha(alpha.clamp(0.05, 1.0)));
                auth::draw_auth(ui, app, fonts, display[0], content_h);
            }
        });

    modals::draw_scripts_modal(ui, app, fonts);
    app.notifications.draw(ui);
    tb_action
}

pub(crate) fn draw_titlebar(
    ui: &Ui,
    app: &mut App,
    fonts: Option<&FontSet>,
    title: &str,
    width: f32,
) -> TitlebarAction {
    let t = theme();
    let m = UiMetrics::default();
    let bar_h = titlebar_height(&m);
    let origin = ui.cursor_screen_pos();
    let bar_rect = Rect::new(origin[0], origin[1], width, bar_h);

    let pad_x = m.medium_padding();
    let gap = m.padding();
    let logo_s = (bar_h * 0.5).round();
    let logo_rect = Placement::inside(bar_rect, [logo_s, logo_s])
        .align(Alignment::CenterLeft)
        .insets(Insets::ZERO.left(pad_x))
        .resolve();

    let title_size = {
        let _bold = fonts.map(|f| f.push_bold(ui));
        ui.calc_text_size(title)
    };
    let title_x = logo_rect.max()[0] + gap;
    let title_y = bar_rect.y + ((bar_rect.h - title_size[1]) * 0.5).round();

    {
        let _bold = fonts.map(|f| f.push_bold(ui));
        let dl = ui.get_window_draw_list();
        dl.add_rect(bar_rect.min(), bar_rect.max(), t.surface_container_low)
            .filled(true)
            .build();
        dl.add_line(
            [bar_rect.x, bar_rect.max()[1] - 1.0],
            [bar_rect.max()[0], bar_rect.max()[1] - 1.0],
            t.outline_variant,
        )
        .build();
        dl.add_text([title_x, title_y], t.on_surface, title);
    }

    logo::draw_mark(
        ui,
        logo_rect.min(),
        logo_s,
        t.primary,
        t.surface_container_low,
    );

    let controls_left = title_x + title_size[0] + pad_x;
    let controls_right_pad = m.half_padding();
    let controls_w = (bar_rect.max()[0] - controls_left - controls_right_pad)
        .max(m.icon_btn_size * 3.0 * m.scale);
    let controls_h = (bar_h - m.padding()).max(m.icon_btn_size * m.scale);
    let controls_rect = Placement::inside(bar_rect, [controls_w, controls_h])
        .align(Alignment::CenterRight)
        .insets(Insets::ZERO.right(controls_right_pad))
        .resolve();

    let mut action = TitlebarAction::None;
    ui.set_cursor_screen_pos(controls_rect.min());
    let _tb_bg = ui.push_style_color(StyleColor::ChildBg, [0.0, 0.0, 0.0, 0.0]);
    let _tb_pad = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
    ui.child_window("##titlebar_controls")
        .size(controls_rect.size())
        .flags(WindowFlags::NO_SCROLLBAR | WindowFlags::NO_SCROLL_WITH_MOUSE)
        .build(|| {
            action = app.titlebar.draw_bar(ui);
        });

    ui.set_cursor_screen_pos([bar_rect.x, bar_rect.max()[1]]);
    action
}

pub(crate) fn draw_main(
    ui: &Ui,
    app: &mut App,
    fonts: Option<&FontSet>,
    width: f32,
    height: f32,
) {
    let t = theme();
    let m = UiMetrics::default();
    app.nav.active_index = index_from_page(app.page);

    let origin = ui.cursor_screen_pos();
    let btn_size = m.nav_item_height * m.scale;
    let rail_pad = m.medium_padding();
    let rail_gap = m.padding();
    let rail_w = btn_size + rail_pad * 2.0;

    let rail_rect = Rect::new(origin[0], origin[1], rail_w, height);
    let body_rect = Rect::new(
        origin[0] + rail_w,
        origin[1],
        (width - rail_w).max(m.row_h() * 5.0),
        height,
    );

    // Centered vertical icon rail: each square button is centered inside rail_rect via Placement,
    // and draw_button uses ContentAlign::Center, ensuring icon_center_x == rail_center_x.
    let mut switched: Option<usize> = None;
    ui.set_cursor_screen_pos(rail_rect.min());
    {
        let _rail_bg = ui.push_style_color(StyleColor::ChildBg, t.surface_container_low);
        let _rail_pad = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        ui.child_window("##nav_rail")
            .size(rail_rect.size())
            .border(false)
            .flags(WindowFlags::NO_SCROLLBAR | WindowFlags::NO_SCROLL_WITH_MOUSE)
            .build(|| {
                {
                    let dl = ui.get_window_draw_list();
                    dl.add_line(
                        [rail_rect.max()[0] - 1.0, rail_rect.y],
                        [rail_rect.max()[0] - 1.0, rail_rect.max()[1]],
                        t.outline_variant,
                    )
                    .build();
                }

                for (idx, item) in app.nav.items.iter_mut().enumerate() {
                    let slot_y = rail_rect.y + rail_pad + idx as f32 * (btn_size + rail_gap);
                    let slot_rect = Rect::new(rail_rect.x, slot_y, rail_rect.w, btn_size);
                    let btn_rect = Placement::inside(slot_rect, [btn_size, btn_size])
                        .align(Alignment::Center)
                        .resolve();

                    ui.set_cursor_screen_pos(btn_rect.min());
                    let mut spec = ButtonSpec::new("##nav_btn", btn_rect.size());
                    spec.icon = item.icon;
                    spec.align = ContentAlign::Center;
                    spec.selected = idx == app.nav.active_index;
                    spec.accent = item.color;
                    spec.fill_idle = false;
                    spec.rounding_selected = true;

                    let _id = ui.push_id_usize(idx);
                    if draw_button(
                        ui,
                        spec,
                        &mut item.hover_anim,
                        Some(&mut item.selection_anim),
                    )
                    .clicked
                    {
                        switched = Some(idx);
                    }
                }
            });
    }

    if let Some(idx) = switched {
        app.nav.active_index = idx;
        app.page = page_from_index(idx);
    }

    if app.page != app.last_page {
        app.last_page = app.page;
        app.page_fade.snap(0.0);
    }
    app.page_fade.set_target(1.0);
    let page_t = app.page_fade.update(ui.io().delta_time);
    let slide_y = (1.0 - page_t) * m.padding();

    ui.set_cursor_screen_pos(body_rect.min());
    let _alpha = ui.push_style_var(StyleVar::Alpha(page_t.clamp(0.05, 1.0)));
    let _body_bg = ui.push_style_color(StyleColor::ChildBg, [0.0, 0.0, 0.0, 0.0]);
    let page_pad = m.medium_padding();
    let _body_pad = ui.push_style_var(StyleVar::WindowPadding([page_pad, page_pad]));
    ui.child_window("##page_body")
        .size(body_rect.size())
        .border(false)
        .flags(WindowFlags::ALWAYS_USE_WINDOW_PADDING | WindowFlags::NO_BACKGROUND)
        .build(|| {
            if slide_y > 0.01 {
                ui.dummy([0.0, slide_y]);
            }
            let content_w = ui.content_region_avail()[0];
            modals::draw_update_banner(ui, app);
            match app.page {
                Page::Products => products::draw_products(ui, app, content_w, false),
                Page::Scripts => products::draw_products(ui, app, content_w, true),
                Page::Profile => profile::draw_profile(ui, app, content_w),
                Page::Settings => settings::draw_settings(ui, app, fonts),
            }
        });
}
