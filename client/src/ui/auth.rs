use super::{draw_input, modals, theme};
use crate::app::App;
use imgui::{StyleVar, Ui, WindowFlags};
use loader_api::ClientRoute;
use simona_ui::style::icons::IconKind;
use simona_ui::style::metrics::{FontSet, UiMetrics};
use simona_ui::style::ui_button::{ButtonSpec, ContentAlign, draw_button};
use simona_ui::style::ui_settings;
use simona_ui::wrapper::layout::{Alignment, Placement, Rect};

pub(crate) fn draw_auth(
    ui: &Ui,
    app: &mut App,
    fonts: Option<&FontSet>,
    width: f32,
    height: f32,
) {
    let t = theme();
    let m = UiMetrics::default();
    let pad_x = m.medium_padding() * 1.75;
    let pad_y = m.medium_padding() * 1.5;
    let gap = m.padding();
    let small_gap = m.half_padding() * 1.5;

    let _pad = ui.push_style_var(StyleVar::WindowPadding([pad_x, pad_y]));
    ui.child_window("##auth_body")
        .size([width, height])
        .flags(
            WindowFlags::ALWAYS_USE_WINDOW_PADDING
                | WindowFlags::NO_SCROLLBAR
                | WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .build(|| {
            let inner_w = ui.content_region_avail()[0];
            modals::draw_update_banner(ui, app);

            if app.register {
                ui.text_colored(t.on_surface_variant, "Enter an invite code to register");
                ui.dummy([0.0, gap]);
            }

            draw_input(
                ui,
                "##nick",
                "Username",
                &mut app.nick,
                false,
                "username",
                inner_w,
            );
            ui.dummy([0.0, gap]);
            draw_input(
                ui,
                "##pass",
                "Password",
                &mut app.password,
                true,
                "password",
                inner_w,
            );
            if app.register {
                ui.dummy([0.0, gap]);
                draw_input(
                    ui,
                    "##invite",
                    "Invite code",
                    &mut app.invite,
                    false,
                    "XXXX-XXXX-XXXX-...",
                    inner_w,
                );
            }

            ui.dummy([0.0, small_gap]);
            ui_settings::draw_toggle_row(
                ui,
                "##rem_toggle",
                "Remember me",
                None,
                &mut app.remember_me,
                &mut app.remember_anim,
                false,
            );
            ui.dummy([0.0, gap]);

            let busy = app.pending.is_some();
            let primary_label = if busy {
                "Working..."
            } else if app.register {
                "Create account"
            } else {
                "Sign in"
            };

            let primary_h = m.nav_item_height * m.scale;
            let mut primary_spec = ButtonSpec::new("##auth_primary", [inner_w, primary_h]);
            primary_spec.label = Some(primary_label);
            primary_spec.icon = Some(if app.register {
                IconKind::Plus
            } else {
                IconKind::Player
            });
            primary_spec.accent = Some(t.primary);
            primary_spec.selected = !busy;
            primary_spec.filled_primary = !busy;
            primary_spec.rounding_selected = true;
            if draw_button(ui, primary_spec, &mut app.primary_btn_anim, None).clicked && !busy {
                app.send(if app.register {
                    ClientRoute::Register
                } else {
                    ClientRoute::Login
                });
            }

            ui.dummy([0.0, gap]);

            let mut sec_spec = ButtonSpec::new("##auth_switch", [inner_w, m.row_h()]);
            sec_spec.label = Some(if app.register {
                "Back to Sign in"
            } else {
                "Register"
            });
            sec_spec.icon = Some(IconKind::Plus);
            sec_spec.align = ContentAlign::Center;
            sec_spec.fill_idle = true;
            if draw_button(ui, sec_spec, &mut app.secondary_btn_anim, None).clicked && !busy {
                app.register = !app.register;
                app.error.clear();
            }

            ui.dummy([0.0, small_gap]);
            let _mono = fonts.map(|f| f.push_mono(ui));
            let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
            let ver_size = ui.calc_text_size(&ver);
            let cur = ui.cursor_pos();
            let row_rect = Rect::new(cur[0], cur[1], inner_w, ver_size[1]);
            let ver_rect = Placement::inside(row_rect, ver_size)
                .align(Alignment::CenterRight)
                .resolve();
            ver_rect.apply_cursor(ui);
            ui.text_colored(t.on_surface_variant, ver);
        });
}
