use crate::{
    api::{self, AuthPayload, Session, Wake},
    live,
    prefs::{self, Prefs},
    remember,
    updater::{self, UpdateEvent},
};
use loader_api::{ClientRoute, obf};
use simona_ui::backend::animation::{AnimValue, Easing};
use simona_ui::style::icons::IconKind;
use simona_ui::style::ui_settings::AccentPickerState;
use simona_ui::wrapper::controllers::{TitlebarController, TitlebarKind};
use simona_ui::wrapper::element::{Element, ElementId};
use simona_ui::wrapper::navigation::{NavItem, NavItemStyle, NavOrientation, Navigation};
use simona_ui::wrapper::notifications::NotificationManager;
use simona_ui::wrapper::windows::WindowButtons;
use simona_ui::wrapper::windows::shell::WindowShell;
use std::sync::mpsc;

#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Page {
    #[default]
    Products,
    Scripts,
    Profile,
    Settings,
}

pub struct ScriptsView {
    pub title: String,
    pub links: Vec<(String, String)>,
    pub pending: bool,
    pub shell: WindowShell,
}

pub type ScriptsRx = mpsc::Receiver<Result<Vec<(String, String)>, &'static str>>;

pub struct App {
    pub nick: String,
    pub password: String,
    pub invite: String,
    pub register: bool,
    pub remember_me: bool,
    pub auto_login: bool,
    pub session: Session,
    pub pending: Option<mpsc::Receiver<Result<Session, &'static str>>>,
    pub running: Option<(String, mpsc::Receiver<Result<(), &'static str>>)>,
    pub scripts: Option<ScriptsRx>,
    pub scripts_view: Option<ScriptsView>,
    pub error: String,
    pub notice: String,
    pub live: Option<mpsc::Receiver<live::Update>>,
    pub page: Page,
    pub compact: bool,
    pub accent_rgb: u32,
    pub accent_picker: AccentPickerState,
    pub search: String,
    pub ui_scale_idx: usize,
    pub wake: Wake,

    // Self-update state
    pub update_rx: Option<mpsc::Receiver<UpdateEvent>>,
    pub update_status: Option<UpdateEvent>,
    pub update_progress_anim: AnimValue,

    // simona-ui controllers & animation state
    pub titlebar: TitlebarController,
    pub nav: Navigation,
    pub notifications: NotificationManager,
    pub auth_fade: AnimValue,
    pub main_fade: AnimValue,
    pub page_fade: AnimValue,
    pub last_page: Page,
    pub remember_anim: AnimValue,
    pub compact_anim: AnimValue,
    pub reset_accent_btn_anim: AnimValue,
    pub settings_update_btn_anim: AnimValue,
    pub primary_btn_anim: AnimValue,
    pub secondary_btn_anim: AnimValue,
    pub portal_btn_anim: AnimValue,
    pub logout_btn_anim: AnimValue,
    pub check_update_btn_anim: AnimValue,
    pub modal_close_anim: AnimValue,
    pub modal_copy_anims: Vec<AnimValue>,
    pub card_hover_anims: Vec<AnimValue>,
    pub card_btn_anims: Vec<AnimValue>,
    pub card_link_anims: Vec<AnimValue>,
    pub last_signed_in: bool,
    pub pending_resize: Option<(f32, f32)>,
}

impl App {
    pub fn new(wake: Wake) -> Self {
        let saved_prefs = prefs::load();

        let mut nav = Navigation::new(
            Element::new(ElementId(102), 0.0, 0.0, 0.0, 0.0),
            NavOrientation::Vertical,
            NavItemStyle::IconOnly,
        );
        nav.push(NavItem::new("products", "Home").with_icon(IconKind::Home));
        nav.push(NavItem::new("scripts", "Scripts").with_icon(IconKind::Scripts));
        nav.push(NavItem::new("profile", "Profile").with_icon(IconKind::Player));
        nav.push(NavItem::new("settings", "Settings").with_icon(IconKind::Sliders));

        Self {
            nick: String::new(),
            password: String::new(),
            invite: String::new(),
            register: false,
            remember_me: false,
            auto_login: false,
            session: Session::default(),
            pending: None,
            running: None,
            scripts: None,
            scripts_view: None,
            error: String::new(),
            notice: String::new(),
            live: None,
            page: Page::Products,
            compact: saved_prefs.compact,
            accent_rgb: saved_prefs.accent_rgb,
            accent_picker: AccentPickerState::new(saved_prefs.accent_rgb),
            search: String::new(),
            ui_scale_idx: 1, // 1.0x
            wake,
            update_rx: None,
            update_status: None,
            update_progress_anim: AnimValue::new(0.0, 0.15, Easing::Standard),
            titlebar: TitlebarController::new(
                Element::new(ElementId(100), 0.0, 0.0, 0.0, 0.0),
                TitlebarKind::Auto,
                WindowButtons {
                    closable: true,
                    minimizable: true,
                    maximizable: false,
                },
            ),
            nav,
            notifications: NotificationManager::new(),
            auth_fade: AnimValue::new(0.0, 0.22, Easing::StandardDecelerate),
            main_fade: AnimValue::new(0.0, 0.22, Easing::StandardDecelerate),
            page_fade: AnimValue::new(1.0, 0.20, Easing::StandardDecelerate),
            last_page: Page::Products,
            remember_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            compact_anim: AnimValue::new(
                if saved_prefs.compact { 1.0 } else { 0.0 },
                0.16,
                Easing::Standard,
            ),
            reset_accent_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            settings_update_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            primary_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            secondary_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            portal_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            logout_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            check_update_btn_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            modal_close_anim: AnimValue::new(0.0, 0.16, Easing::Standard),
            modal_copy_anims: Vec::new(),
            card_hover_anims: Vec::new(),
            card_btn_anims: Vec::new(),
            card_link_anims: Vec::new(),
            last_signed_in: false,
            pending_resize: None,
        }
    }

    pub fn signed_in(&self) -> bool {
        !self.session.token.is_empty()
    }

    pub fn set_accent_rgb(&mut self, rgb: u32) {
        let rgb = rgb & 0x00FF_FFFF;
        if self.accent_rgb != rgb {
            self.accent_rgb = rgb;
            self.accent_picker.sync_from_rgb(rgb);
            self.save_prefs();
        }
    }

    pub fn save_prefs(&self) {
        let _ = prefs::save(&Prefs {
            accent_rgb: self.accent_rgb,
            compact: self.compact,
        });
    }

    pub fn start_update_check(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        self.update_rx = Some(updater::spawn_check_and_update(self.wake.clone()));
    }

    pub fn try_auto_login(&mut self) {
        let saved = match remember::load() {
            Ok(Some(saved)) => saved,
            Ok(None) => return,
            Err(error) => {
                self.error = error.into();
                return;
            }
        };
        self.nick = saved.nick.clone();
        self.remember_me = true;
        self.remember_anim.snap(1.0);
        self.auto_login = true;
        let payload = AuthPayload::Remember {
            remember_token: saved.token.clone(),
        };
        let session = Session::default();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(session.request(ClientRoute::RememberLogin, payload));
            wake();
        });
    }

    pub fn send(&mut self, route: ClientRoute) {
        if self.pending.is_some() {
            return;
        }
        self.error.clear();
        self.notice.clear();
        let session = self.session.clone();
        let payload = if route == ClientRoute::Logout {
            let saved_tok = remember::load().ok().flatten().map(|s| s.token.clone());
            let clear_error = remember::clear().err();
            if let Some(error) = clear_error {
                self.error = error.into();
            }
            self.reset();
            AuthPayload::Logout {
                remember_token: saved_tok,
            }
        } else {
            let p = AuthPayload::Credentials {
                nick: self.nick.clone(),
                password: std::mem::take(&mut self.password),
                invite: if route == ClientRoute::Register {
                    Some(std::mem::take(&mut self.invite))
                } else {
                    None
                },
                remember: self.remember_me,
            };
            obf::zeroize_string(&mut self.password);
            obf::zeroize_string(&mut self.invite);
            p
        };
        self.auto_login = false;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(session.request(route, payload));
            wake();
        });
    }

    pub fn launch(&mut self, id: String) {
        if self.running.is_some() || self.session.token.is_empty() {
            return;
        }
        self.error.clear();
        self.notice.clear();
        let rx = api::spawn_run(self.session.token.clone(), id.clone(), self.wake.clone());
        self.running = Some((id, rx));
    }

    pub fn load_scripts(&mut self, id: String, title: String) {
        if self.scripts.is_some() || self.session.token.is_empty() {
            return;
        }
        self.error.clear();
        let mut shell = WindowShell::new_open();
        shell.open();
        self.scripts_view = Some(ScriptsView {
            title,
            links: Vec::new(),
            pending: true,
            shell,
        });
        let token = self.session.token.clone();
        let (tx, rx) = mpsc::channel();
        self.scripts = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(api::fetch_scripts(&token, &id));
            wake();
        });
    }

    pub fn reset(&mut self) {
        self.live = None;
        self.running = None;
        self.scripts = None;
        self.scripts_view = None;
        obf::zeroize_string(&mut self.session.token);
        self.session = Session::default();
        self.page = Page::Products;
        self.search.clear();
    }

    pub fn receive(&mut self) {
        // Poll self-update channel
        if let Some(rx) = &self.update_rx {
            let mut finished = false;
            while let Ok(ev) = rx.try_recv() {
                match &ev {
                    UpdateEvent::UpToDate | UpdateEvent::Failed(_) => finished = true,
                    UpdateEvent::Downloading {
                        downloaded, total, ..
                    } => {
                        let frac = if *total > 0 {
                            (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        self.update_progress_anim.set_target(frac);
                    }
                    UpdateEvent::Verifying { .. } | UpdateEvent::Restarting { .. } => {
                        self.update_progress_anim.set_target(1.0);
                    }
                    UpdateEvent::Checking => {}
                }
                self.update_status = Some(ev);
            }
            if finished {
                self.update_rx = None;
            }
        }

        match self.scripts.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(Ok(links))) => {
                if let Some(view) = &mut self.scripts_view {
                    view.links = links;
                    view.pending = false;
                }
                self.scripts = None;
            }
            Some(Ok(Err(error))) => {
                self.scripts = None;
                self.scripts_view = None;
                self.error = error.into();
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.scripts = None;
                self.scripts_view = None;
                self.error = "Connection closed".into();
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }

        if let Some((_, rx)) = self.running.as_ref() {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.running = None;
                    self.notice = "Product launched".into();
                }
                Ok(Err(err)) => {
                    self.running = None;
                    self.error = err.into();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.running = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        let Some(rx) = self.pending.as_ref().or(self.live.as_ref()) else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Disconnected) => Err("Connection closed"),
            Err(_) => return,
        };
        let first = self.pending.take().is_some();
        let was_auto = self.auto_login;
        self.auto_login = false;
        match result {
            Ok(mut session) => {
                if !session.nick.is_empty() {
                    self.nick = session.nick.clone();
                }
                if let Some(mut rt) = session.rotated_remember.take() {
                    if self.remember_me
                        && let Err(error) = remember::save(&self.nick, &rt)
                    {
                        self.remember_me = false;
                        self.error = error.into();
                    }
                    obf::zeroize_string(&mut rt);
                }
                if first && !session.token.is_empty() {
                    self.live = Some(live::listen(session.clone(), self.wake.clone()));
                }
                self.session = session;
            }
            Err(error) => {
                if was_auto {
                    let _ = remember::clear();
                    self.reset();
                } else {
                    self.reset();
                    self.error = error.into();
                }
            }
        }

        let now_signed = self.signed_in();
        if now_signed != self.last_signed_in {
            self.last_signed_in = now_signed;
            if now_signed {
                self.main_fade.snap(0.0);
                self.pending_resize = Some(crate::ui::MAIN_SIZE);
            } else {
                self.auth_fade.snap(0.0);
                self.pending_resize = Some(crate::ui::AUTH_SIZE);
            }
        }
    }
}
