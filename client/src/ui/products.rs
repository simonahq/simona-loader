use super::{button_width, draw_input, theme};
use crate::app::App;
use imgui::Ui;
use simona_ui::backend::animation::{AnimValue, Easing, lerp_color};
use simona_ui::style::icons::{self, IconKind};
use simona_ui::style::metrics::UiMetrics;
use simona_ui::style::ui_button::{ButtonSpec, draw_button};
use simona_ui::wrapper::layout::{Alignment, Insets, Placement, Rect};

pub(crate) fn draw_products(ui: &Ui, app: &mut App, width: f32, only_scripts: bool) {
    let t = theme();
    let m = UiMetrics::default();

    draw_input(
        ui,
        "##search",
        "",
        &mut app.search,
        false,
        "Search products...",
        width,
    );
    ui.dummy([0.0, m.medium_padding()]);

    let query = app.search.to_lowercase();
    let items: Vec<_> = app
        .session
        .items
        .iter()
        .filter(|(_, item)| {
            if only_scripts && !item.has_scripts {
                return false;
            }
            if !query.is_empty() && !item.title.to_lowercase().contains(&query) {
                return false;
            }
            true
        })
        .map(|(id, item)| (id.clone(), item.clone()))
        .collect();

    if items.is_empty() {
        ui.text_colored(
            t.on_surface_variant,
            if only_scripts {
                "No script hubs available"
            } else {
                "No matching products"
            },
        );
        return;
    }

    if app.card_hover_anims.len() < items.len() {
        app.card_hover_anims
            .resize_with(items.len(), || AnimValue::new(0.0, 0.14, Easing::Standard));
    }
    if app.card_btn_anims.len() < items.len() {
        app.card_btn_anims
            .resize_with(items.len(), || AnimValue::new(0.0, 0.16, Easing::Standard));
        app.card_link_anims
            .resize_with(items.len(), || AnimValue::new(0.0, 0.16, Easing::Standard));
    }

    let active_id = app.running.as_ref().map(|(id, _)| id.clone());
    let card_h = if app.compact {
        m.card_height_compact * m.scale
    } else {
        m.card_height_with_sub * m.scale
    };
    let card_pad_x = m.medium_padding();
    let gap = m.padding();
    let row_gap = m.row_gap * m.scale;
    let btn_h = m.row_h();
    let icon_s = (card_h * 0.30).clamp(14.0 * m.scale, 20.0 * m.scale);
    let line_h = ui.text_line_height();
    let line_gap = m.half_padding() * 0.75;
    let dot_r = (line_h * 0.22).clamp(2.5 * m.scale, 4.0 * m.scale);
    let card_rounding = m.rounding_for(m.row_h(), false);

    let mut to_run: Option<String> = None;
    let mut to_scripts: Option<(String, String)> = None;

    for (idx, (id, item)) in items.iter().enumerate() {
        let is_running = active_id.as_deref() == Some(id.as_str());
        let pos = ui.cursor_screen_pos();
        let card_rect = Rect::new(pos[0], pos[1], width, card_h);
        let inner_rect = card_rect.inset(Insets::xy(card_pad_x, 0.0));

        let mouse = ui.io().mouse_pos;
        let card_hovered = mouse[0] >= card_rect.x
            && mouse[0] <= card_rect.max()[0]
            && mouse[1] >= card_rect.y
            && mouse[1] <= card_rect.max()[1];
        app.card_hover_anims[idx].set_target(if card_hovered { 1.0 } else { 0.0 });
        let hov_t = app.card_hover_anims[idx].update(ui.io().delta_time);
        let card_bg = lerp_color(t.surface_container, t.surface_container_high, hov_t);
        let card_border = lerp_color(t.outline_variant, t.outline, hov_t);

        let (dot_color, status_text) = if is_running {
            (t.warn, "Running...")
        } else if item.available && !only_scripts {
            (t.ok, "Ready")
        } else if item.has_scripts {
            (t.primary, "Scripts")
        } else {
            (t.on_surface_variant, "Unavailable")
        };

        let show_launch = item.available && !only_scripts;
        let show_links = item.has_scripts;
        let launch_label = if is_running { "Running..." } else { "Launch" };
        let launch_w = if show_launch {
            button_width(ui, launch_label, true, btn_h, &m)
        } else {
            0.0
        };
        let links_w = if show_links {
            button_width(ui, "Links", true, btn_h, &m)
        } else {
            0.0
        };
        let buttons_w = launch_w + links_w + if show_launch && show_links { gap } else { 0.0 };

        let icon_rect = Placement::inside(inner_rect, [icon_s, icon_s])
            .align(Alignment::CenterLeft)
            .resolve();
        let text_x = icon_rect.max()[0] + card_pad_x;
        let text_max_x = (inner_rect.max()[0] - buttons_w - gap).max(text_x + card_pad_x);
        let text_block_h = line_h * 2.0 + line_gap;
        let text_top = card_rect.y + (card_rect.h - text_block_h) * 0.5;
        let status_y = text_top + line_h + line_gap;
        let dot_center = [text_x + dot_r, status_y + line_h * 0.5];
        let status_text_x = text_x + dot_r * 2.0 + m.half_padding() * 1.5;

        {
            let dl = ui.get_window_draw_list();
            dl.add_rect(card_rect.min(), card_rect.max(), card_bg)
                .filled(true)
                .rounding(card_rounding)
                .build();
            dl.add_rect(card_rect.min(), card_rect.max(), card_border)
                .rounding(card_rounding)
                .build();
            dl.with_clip_rect(
                [text_x, card_rect.y],
                [text_max_x, card_rect.max()[1]],
                || {
                    dl.add_text([text_x, text_top], t.on_surface, &item.title);
                    dl.add_circle(dot_center, dot_r, dot_color)
                        .filled(true)
                        .build();
                    dl.add_text([status_text_x, status_y], t.on_surface_variant, status_text);
                },
            );
        }

        icons::draw_icon(
            ui,
            if only_scripts || (!item.available && item.has_scripts) {
                IconKind::FileCode
            } else {
                IconKind::Package
            },
            icon_rect.min(),
            icon_s,
            dot_color,
        );

        let mut right_offset = 0.0;
        if show_launch {
            let btn_rect = Placement::inside(inner_rect, [launch_w, btn_h])
                .align(Alignment::CenterRight)
                .offset(-right_offset, 0.0)
                .resolve();
            ui.set_cursor_screen_pos(btn_rect.min());
            let mut spec = ButtonSpec::new("##run", btn_rect.size());
            spec.label = Some(launch_label);
            spec.icon = Some(IconKind::Play);
            spec.accent = Some(t.primary);
            spec.selected = active_id.is_none();
            spec.filled_primary = active_id.is_none() && !is_running;
            spec.rounding_selected = true;
            let _id = ui.push_id_usize(idx);
            if draw_button(ui, spec, &mut app.card_btn_anims[idx], None).clicked
                && active_id.is_none()
            {
                to_run = Some(id.clone());
            }
            right_offset += launch_w + gap;
        }

        if show_links {
            let btn_rect = Placement::inside(inner_rect, [links_w, btn_h])
                .align(Alignment::CenterRight)
                .offset(-right_offset, 0.0)
                .resolve();
            ui.set_cursor_screen_pos(btn_rect.min());
            let mut spec = ButtonSpec::new("##links", btn_rect.size());
            spec.label = Some("Links");
            spec.icon = Some(IconKind::Link);
            spec.fill_idle = true;
            let _id = ui.push_id_usize(idx);
            if draw_button(ui, spec, &mut app.card_link_anims[idx], None).clicked {
                to_scripts = Some((id.clone(), item.title.clone()));
            }
        }

        ui.set_cursor_screen_pos([card_rect.x, card_rect.max()[1] + row_gap]);
    }

    if let Some(id) = to_run {
        app.launch(id);
    }
    if let Some((id, title)) = to_scripts {
        app.load_scripts(id, title);
    }
}
