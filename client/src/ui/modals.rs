use super::{button_width, theme};
use crate::{app::App, updater::UpdateEvent};
use imgui::Ui;
use simona_ui::backend::animation::{AnimValue, Easing};
use simona_ui::style::icons::IconKind;
use simona_ui::style::metrics::{FontSet, UiMetrics};
use simona_ui::style::ui_button::{ButtonSpec, draw_button};
use simona_ui::wrapper::layout::{Insets, Rect};

pub(crate) fn draw_update_banner(ui: &Ui, app: &mut App) {
    let Some(status) = app.update_status.clone() else {
        return;
    };
    let t = theme();
    let m = UiMetrics::default();
    let (label, frac, color) = match status {
        UpdateEvent::Checking | UpdateEvent::UpToDate => return,
        UpdateEvent::Downloading {
            version,
            downloaded,
            total,
        } => {
            let frac = app.update_progress_anim.update(ui.io().delta_time);
            let pct = downloaded.saturating_mul(100).checked_div(total).unwrap_or(0);
            (
                format!("Updating to v{version} ({pct}%)..."),
                Some(frac),
                t.primary,
            )
        }
        UpdateEvent::Verifying { version } => (
            format!("Verifying v{version} checksum..."),
            Some(1.0),
            t.secondary,
        ),
        UpdateEvent::Restarting { version } => (
            format!("Restarting into v{version}..."),
            Some(1.0),
            t.ok,
        ),
        UpdateEvent::Failed(err) => {
            app.notifications.error(format!("Update failed: {err}"));
            app.update_status = None;
            return;
        }
    };

    let pos = ui.cursor_screen_pos();
    let w = ui.content_region_avail()[0];
    let pad_x = m.medium_padding();
    let pad_y = m.padding();
    let line_h = ui.text_line_height();
    let bar_h = m.half_padding();
    let gap = m.half_padding();
    let banner_h = pad_y * 2.0 + line_h + if frac.is_some() { gap + bar_h } else { 0.0 };
    let banner_rect = Rect::new(pos[0], pos[1], w, banner_h);
    let inner_rect = banner_rect.inset(Insets::xy(pad_x, pad_y));
    let rounding = m.rounding_for(m.row_h(), false);
    let bar_rounding = m.pill_rounding(bar_h);

    {
        let dl = ui.get_window_draw_list();
        dl.add_rect(banner_rect.min(), banner_rect.max(), t.surface_container)
            .filled(true)
            .rounding(rounding)
            .build();
        dl.add_rect(banner_rect.min(), banner_rect.max(), t.outline_variant)
            .rounding(rounding)
            .build();
        dl.add_text(inner_rect.min(), t.on_surface, &label);
        if let Some(f) = frac {
            let bar_y = inner_rect.y + line_h + gap;
            let bar_w = inner_rect.w.max(bar_h * 2.0);
            let bar_rect = Rect::new(inner_rect.x, bar_y, bar_w, bar_h);
            dl.add_rect(bar_rect.min(), bar_rect.max(), t.surface_container_highest)
                .filled(true)
                .rounding(bar_rounding)
                .build();
            let fill_w = (bar_w * f.clamp(0.0, 1.0)).max(bar_h * 0.5);
            dl.add_rect(bar_rect.min(), [bar_rect.x + fill_w, bar_rect.max()[1]], color)
                .filled(true)
                .rounding(bar_rounding)
                .build();
        }
    }
    ui.dummy([w, banner_h + m.padding()]);
}

pub(crate) fn draw_scripts_modal(ui: &Ui, app: &mut App, fonts: Option<&FontSet>) {
    let Some(view) = &mut app.scripts_view else {
        return;
    };
    let t = theme();
    let m = UiMetrics::default();
    let title = format!("Links · {}", view.title);
    let mut copy_url: Option<String> = None;

    if app.modal_copy_anims.len() < view.links.len() {
        app.modal_copy_anims
            .resize_with(view.links.len(), || AnimValue::new(0.0, 0.16, Easing::Standard));
    }

    let modal_w = (ui.io().display_size[0] * 0.65).clamp(320.0 * m.scale, 520.0 * m.scale);
    let copy_h = (m.row_h() * 0.85).round();
    let copy_w = button_width(ui, "Copy", true, copy_h, &m);
    let close_h = m.row_h();
    let close_w = button_width(ui, "Close", false, close_h, &m);
    let gap = m.padding();

    let open = view.shell.draw(ui, &title, None, modal_w, false, true, |ui| {
        let mut close = false;
        if view.pending {
            ui.text_colored(t.on_surface_variant, "Loading script links...");
        } else if view.links.is_empty() {
            ui.text_colored(t.on_surface_variant, "No text files in this product.");
        } else {
            for (idx, (path, url)) in view.links.iter().enumerate() {
                ui.text_colored(t.primary, path);
                {
                    let _mono = fonts.map(|f| f.push_mono(ui));
                    ui.text_wrapped(url);
                }
                let mut copy_spec = ButtonSpec::new("##copy_link", [copy_w, copy_h]);
                copy_spec.label = Some("Copy");
                copy_spec.icon = Some(IconKind::Copy);
                let _id = ui.push_id_usize(idx);
                if draw_button(ui, copy_spec, &mut app.modal_copy_anims[idx], None).clicked {
                    copy_url = Some(url.clone());
                }
                ui.dummy([0.0, gap]);
            }
        }
        ui.dummy([0.0, gap]);
        let mut close_spec = ButtonSpec::new("##close_links", [close_w, close_h]);
        close_spec.label = Some("Close");
        if draw_button(ui, close_spec, &mut app.modal_close_anim, None).clicked {
            close = true;
        }
        close
    });

    if let Some(url) = copy_url {
        ui.set_clipboard_text(url);
        app.notifications.success("Link copied to clipboard");
    }
    if !open {
        app.scripts_view = None;
    }
}
