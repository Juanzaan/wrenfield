//! Launcher GUI state and painting (Day 1–2 shell: navigation, Home card, Settings, config).
//!
//! `App` is pure state + GDI painting; it never touches Win32 directly. External effects
//! (opening folders in Explorer) are queued as [`External`] values and drained by `win32.rs`.

use std::path::PathBuf;

use windows::Win32::Foundation::COLORREF;

use super::config::{ConfigPaths, GuiConfig, MEMORY_MAX_MB, MEMORY_MIN_MB, MEMORY_STEP_MB};
use super::render::{Align, FontRole, Rect, Renderer};
use super::theme::{self, Metrics};
use crate::profile::LunarLauncherSettings;

/// Sidebar destinations. `Settings` sits at the bottom of the rail; the other three are the
/// main list. `Logs` becomes the Mission-Control-lite view on Day 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Profiles,
    Servers,
    Logs,
    Settings,
}

impl Screen {
    pub const TOP: [Screen; 4] = [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs];

    pub fn label(self) -> &'static str {
        match self {
            Screen::Home => "Home",
            Screen::Profiles => "Profiles",
            Screen::Servers => "Servers",
            Screen::Logs => "Logs",
            Screen::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Screen::Home => "Selected version, launch action and status at a glance.",
            Screen::Profiles => "Lunar profiles and per-profile mod summaries.",
            Screen::Servers => "Saved servers for quickplay joins.",
            Screen::Logs => "Live launcher and game log stream.",
            Screen::Settings => "Memory, paths and launcher defaults for this install.",
        }
    }

    pub fn placeholder_bullets(self) -> &'static [&'static str] {
        match self {
            Screen::Home => &[],
            Screen::Profiles => &[
                "Lists profiles from Lunar's profile_manager.json (read-only).",
                "Mod counts from mods.json and per-mod override files.",
                "Use profile switches the active launch profile.",
            ],
            Screen::Servers => &[
                "Editable list stored in %APPDATA%\\ojbs\\servers.json.",
                "Click a row to launch straight into the server.",
                "Default rows: Hypixel (mc.hypixel.net), astralmc.cc.",
            ],
            Screen::Logs => &[
                "Streams launcher stages and game stdout/stderr live.",
                "Filter box, Copy info, Open logs folder.",
                "Writes %APPDATA%\\ojbs\\logs\\launcher-*.log and game-*.log.",
            ],
            Screen::Settings => &[],
        }
    }

    pub fn placeholder_title(self) -> &'static str {
        match self {
            Screen::Profiles => "Profiles arrives with the Day 4 slice.",
            Screen::Servers => "Servers arrives with the Day 4 slice.",
            Screen::Logs => "Mission Control lite arrives with the Day 3 slice.",
            _ => "",
        }
    }
}

/// Every clickable region is registered with one of these during paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nav(Screen),
    Play,
    VersionChip,
    AccountChip,
    GoSettings,
    MemoryDown,
    MemoryUp,
    OpenDataFolder,
    OpenLogsFolder,
    OpenLunarFolder,
    ResetFromLunar,
}

/// Side effects the Win32 layer performs after an input event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum External {
    OpenPath(PathBuf),
}

/// Status strip tone (drives the dot colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Idle,
    Info,
    Ok,
    Error,
}

#[derive(Debug, Clone, Copy)]
struct Hit {
    rect: Rect,
    action: Action,
}

/// Pixel layout derived from the client size and DPI for one paint pass.
#[derive(Debug, Clone, Copy)]
struct Layout {
    w: i32,
    h: i32,
    m: Metrics,
    top_bar: Rect,
    rail: Rect,
    content: Rect,
    inner: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
}

pub struct App {
    pub config: GuiConfig,
    pub paths: ConfigPaths,
    pub screen: Screen,
    pub hover: Option<Action>,
    pub pressed: Option<Action>,
    pub status_title: &'static str,
    pub status: String,
    pub status_tone: Tone,
    lunar_defaults: LunarLauncherSettings,
    lunar_found: bool,
    hits: Vec<Hit>,
    layout: Option<Layout>,
    pending: Vec<External>,
}

impl App {
    pub fn new(config: GuiConfig, paths: ConfigPaths) -> Self {
        let lunar_defaults = crate::profile::load(&paths.lunar_settings);
        let lunar_found = paths.lunar_settings.is_file();
        Self {
            config,
            paths,
            screen: Screen::Home,
            hover: None,
            pressed: None,
            status_title: "Idle",
            status: "Launch worker lands on Day 3. Navigation, Home and Settings are live."
                .to_string(),
            status_tone: Tone::Idle,
            lunar_defaults,
            lunar_found,
            hits: Vec::new(),
            layout: None,
            pending: Vec::new(),
        }
    }

    // -- external effects ---------------------------------------------------

    pub fn take_external(&mut self) -> Vec<External> {
        std::mem::take(&mut self.pending)
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.status_title = "Error";
        self.status = message.into();
        self.status_tone = Tone::Error;
    }

    fn set_status(&mut self, title: &'static str, message: impl Into<String>, tone: Tone) {
        self.status_title = title;
        self.status = message.into();
        self.status_tone = tone;
    }

    // -- input --------------------------------------------------------------

    fn action_at(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .map(|h| h.action)
    }

    /// Cursor kind at a client pixel: true when over a clickable region.
    pub fn wants_hand_cursor(&self) -> bool {
        self.hover.is_some()
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) -> bool {
        let now = self.action_at(x, y);
        if now != self.hover {
            self.hover = now;
            return true;
        }
        false
    }

    pub fn on_mouse_leave(&mut self) -> bool {
        if self.hover.is_some() {
            self.hover = None;
            return true;
        }
        false
    }

    pub fn on_mouse_down(&mut self, x: i32, y: i32) -> bool {
        let hit = self.action_at(x, y);
        let changed = hit != self.pressed || hit != self.hover;
        self.pressed = hit;
        self.hover = hit;
        changed
    }

    pub fn on_mouse_up(&mut self, x: i32, y: i32) -> bool {
        let pressed = self.pressed.take();
        let now = self.action_at(x, y);
        self.hover = now;
        if let (Some(a), Some(b)) = (pressed, now) {
            if a == b {
                self.perform(b);
            }
        }
        true
    }

    /// Run a click action. Public so tests can drive it without a window.
    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Nav(screen) => {
                self.screen = screen;
                self.hover = None;
                self.pressed = None;
            }
            Action::GoSettings => {
                self.screen = Screen::Settings;
                self.hover = None;
                self.pressed = None;
            }
            Action::Play => self.set_status(
                "Day 3",
                "Play is a placeholder here: the launch worker, log stream and account resolution arrive on Day 3.",
                Tone::Info,
            ),
            Action::VersionChip => self.set_status(
                "Version",
                "Only Minecraft 1.8.9 is wired in this slice; version picking arrives with Profiles on Day 4.",
                Tone::Info,
            ),
            Action::AccountChip => self.set_status(
                "Accounts",
                "The account chip is a placeholder; the Lunar account drawer lands on Day 4.",
                Tone::Info,
            ),
            Action::MemoryDown => self.step_memory(-(MEMORY_STEP_MB as i32)),
            Action::MemoryUp => self.step_memory(MEMORY_STEP_MB as i32),
            Action::ResetFromLunar => {
                self.config.memory_mb = self
                    .lunar_defaults
                    .allocated_memory_mb
                    .unwrap_or(super::config::DEFAULT_MEMORY_MB);
                self.config.game_dir = self
                    .lunar_defaults
                    .game_directory
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.config.sanitize();
                self.persist("Memory and game directory reset from Lunar defaults.");
            }
            Action::OpenDataFolder => {
                let dir = self.paths.data_dir.clone();
                self.open_folder(dir, "Data folder");
            }
            Action::OpenLogsFolder => {
                let dir = self.paths.logs_dir.clone();
                self.open_folder(dir, "Logs folder");
            }
            Action::OpenLunarFolder => {
                let dir = self.paths.lunar_dir.clone();
                if self.lunar_found {
                    self.pending.push(External::OpenPath(dir.clone()));
                    self.set_status(
                        "Launcher",
                        format!("Opened {} (read-only).", dir.display()),
                        Tone::Info,
                    );
                } else {
                    self.set_status(
                        "Launcher",
                        format!("Lunar folder not found at {}.", dir.display()),
                        Tone::Error,
                    );
                }
            }
        }
    }

    fn step_memory(&mut self, delta: i32) {
        let next = step_memory(self.config.memory_mb, delta);
        if next == self.config.memory_mb {
            return;
        }
        self.config.memory_mb = next;
        self.persist(&format!("Memory set to {next} MB."));
    }

    fn open_folder(&mut self, dir: PathBuf, label: &str) {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.set_status(
                "Error",
                format!("Could not create {label} at {}: {e}", dir.display()),
                Tone::Error,
            );
            return;
        }
        self.pending.push(External::OpenPath(dir.clone()));
        self.set_status(
            "Launcher",
            format!("Opened {label}: {}", dir.display()),
            Tone::Info,
        );
    }

    fn persist(&mut self, ok_message: &str) {
        self.config.sanitize();
        match self.config.save(&self.paths.own) {
            Ok(()) => {
                let msg = format!("{ok_message} Saved to {}.", self.paths.own.display());
                self.set_status("Settings", msg, Tone::Ok);
            }
            Err(e) => self.set_status(
                "Error",
                format!("Could not save {}: {e}", self.paths.own.display()),
                Tone::Error,
            ),
        }
    }

    // -- painting -----------------------------------------------------------

    fn compute_layout(&self, r: &Renderer, w: i32, h: i32) -> Layout {
        let m = r.metrics();
        let top_h = m.px(theme::TOP_BAR_H);
        let rail_w = m.px(theme::RAIL_W);
        let pad = m.px(theme::CONTENT_PAD);
        let top_bar = Rect::new(0, 0, w, top_h);
        let rail = Rect::new(0, top_bar.bottom(), rail_w, (h - top_bar.bottom()).max(0));
        let content = Rect::new(
            rail.right(),
            top_bar.bottom(),
            (w - rail.right()).max(0),
            (h - top_bar.bottom()).max(0),
        );
        let inner = content.inset(pad, pad);
        Layout {
            w,
            h,
            m,
            top_bar,
            rail,
            content,
            inner,
        }
    }

    /// Paint one frame into `r`. Rebuilds the hit-region table from the same layout pass.
    pub fn paint(&mut self, r: &mut Renderer, w: i32, h: i32) {
        self.hits.clear();
        r.clear(theme::BG);
        let layout = self.compute_layout(r, w, h);
        self.paint_top_bar(r, &layout);
        self.paint_rail(r, &layout);
        let saved = r.push_clip(layout.content);
        match self.screen {
            Screen::Home => self.paint_home(r, &layout),
            Screen::Settings => self.paint_settings(r, &layout),
            other => self.paint_placeholder(r, &layout, other),
        }
        r.pop_clip(saved);
        self.layout = Some(layout);
    }

    fn register(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit { rect, action });
    }

    fn button_state(&self, action: Action) -> (bool, bool) {
        let hovered = self.hover == Some(action);
        let pressed = hovered && self.pressed == Some(action);
        (hovered, pressed)
    }

    fn button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        label: &str,
        kind: ButtonKind,
        role: FontRole,
        action: Action,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = self.button_state(action);
        let (bg, fg, border) = match kind {
            ButtonKind::Primary => {
                let bg = if pressed {
                    theme::ACCENT_PRESSED
                } else if hovered {
                    theme::ACCENT_HOVER
                } else {
                    theme::ACCENT
                };
                (bg, theme::BG, None)
            }
            ButtonKind::Secondary => {
                let bg = if pressed {
                    theme::RAISED
                } else if hovered {
                    theme::HOVER
                } else {
                    theme::RAISED
                };
                (bg, theme::TEXT, Some(theme::BORDER))
            }
        };
        let radius = m.px(theme::RADIUS_BUTTON);
        r.fill_round_rect(rect, radius, bg);
        if let Some(b) = border {
            r.stroke_round_rect(rect, radius, b, 1);
        }
        r.text(label, rect, role, fg, Align::Center);
        self.register(rect, action);
    }

    fn button_width(&mut self, r: &mut Renderer, label: &str) -> i32 {
        let m = r.metrics();
        r.text_width(label, FontRole::BodySemibold) + m.px(28)
    }

    fn paint_card(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let radius = m.px(theme::RADIUS_CARD);
        r.fill_round_rect(rect, radius, theme::PANEL);
        r.stroke_round_rect(rect, radius, theme::BORDER, 1);
    }

    fn paint_top_bar(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let bar = l.top_bar;
        r.fill_rect(bar, theme::BG);
        r.line(bar.x, bar.bottom() - 1, bar.right(), bar.bottom() - 1, theme::BORDER);

        // Brand: accent ring + "ojbs" + muted "launcher".
        let pad = m.px(20);
        let logo_size = m.px(26);
        let logo = Rect::new(
            bar.x + pad,
            bar.y + (bar.h - logo_size) / 2,
            logo_size,
            logo_size,
        );
        r.fill_round_rect(logo, m.px(7), theme::ACCENT);
        let hole = m.px(10);
        r.fill_round_rect(
            Rect::new(
                logo.x + (logo.w - hole) / 2,
                logo.y + (logo.h - hole) / 2,
                hole,
                hole,
            ),
            m.px(3),
            theme::BG,
        );
        let brand_x = logo.right() + m.px(10);
        let brand_w = r.text_width(theme::BRAND, FontRole::Brand);
        r.text(
            theme::BRAND,
            Rect::new(brand_x, bar.y, brand_w + m.px(4), bar.h),
            FontRole::Brand,
            theme::TEXT,
            Align::Left,
        );
        let sub_x = brand_x + brand_w + m.px(8);
        r.text(
            "launcher",
            Rect::new(sub_x, bar.y, m.px(100), bar.h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // Account chip placeholder (top right).
        let account_label = if self.config.account.mode == "offline" {
            self.config.account.offline_name.clone()
        } else {
            "Guest".to_string()
        };
        let chip_h = m.px(32);
        let chip_w = m.px(34) + r.text_width(&account_label, FontRole::BodySemibold) + m.px(36);
        let chip = Rect::new(
            bar.right() - pad - chip_w,
            bar.y + (bar.h - chip_h) / 2,
            chip_w,
            chip_h,
        );
        let (hovered, pressed) = self.button_state(Action::AccountChip);
        let chip_bg = if pressed {
            theme::RAISED
        } else if hovered {
            theme::HOVER
        } else {
            theme::RAISED
        };
        r.fill_round_rect(chip, chip_h / 2, chip_bg);
        r.stroke_round_rect(chip, chip_h / 2, theme::BORDER, 1);
        let avatar_r = m.px(11);
        let avatar_cx = chip.x + m.px(14) + avatar_r;
        let avatar_cy = chip.y + chip.h / 2;
        r.fill_circle(avatar_cx, avatar_cy, avatar_r, theme::ACCENT);
        let name_x = avatar_cx + avatar_r + m.px(8);
        let name_w = r.text_width(&account_label, FontRole::BodySemibold);
        r.text(
            &account_label,
            Rect::new(name_x, chip.y, name_w + m.px(2), chip.h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        // Chevron "v".
        let cx = chip.right() - m.px(16);
        let cy = chip.y + chip.h / 2;
        let arm = m.px(4);
        let drop = m.px(2);
        r.line(cx - arm, cy - drop, cx, cy + drop, theme::TEXT_DIM);
        r.line(cx, cy + drop, cx + arm, cy - drop, theme::TEXT_DIM);
        self.register(chip, Action::AccountChip);
    }

    fn paint_rail(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let rail = l.rail;
        r.fill_rect(rail, theme::PANEL);
        r.line(rail.right() - 1, rail.y, rail.right() - 1, rail.bottom(), theme::BORDER);

        let side = m.px(10);
        let item_h = m.px(theme::RAIL_ITEM_H);
        let gap = m.px(6);
        let mut y = rail.y + m.px(16);
        for screen in Screen::TOP {
            let row = Rect::new(rail.x + side, y, rail.w - side * 2, item_h);
            self.paint_rail_item(r, row, screen);
            y += item_h + gap;
        }

        // Bottom: Settings above the version caption.
        let caption_h = m.px(22);
        let caption_y = rail.bottom() - m.px(14) - caption_h;
        let settings_row = Rect::new(
            rail.x + side,
            caption_y - m.px(10) - item_h,
            rail.w - side * 2,
            item_h,
        );
        self.paint_rail_item(r, settings_row, Screen::Settings);
        r.text(
            theme::VERSION_LABEL,
            Rect::new(rail.x + m.px(20), caption_y, rail.w - m.px(30), caption_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
    }

    fn paint_rail_item(&mut self, r: &mut Renderer, row: Rect, screen: Screen) {
        let m = r.metrics();
        let action = Action::Nav(screen);
        let active = self.screen == screen;
        let (hovered, pressed) = self.button_state(action);
        let radius = m.px(8);
        if active || hovered {
            let bg = if pressed {
                theme::RAISED
            } else if hovered {
                theme::HOVER
            } else {
                theme::RAISED
            };
            r.fill_round_rect(row, radius, bg);
        }
        if active {
            let bar_w = m.px(3);
            let bar_h = (row.h - m.px(16)).max(m.px(8));
            r.fill_round_rect(
                Rect::new(row.x, row.y + (row.h - bar_h) / 2, bar_w, bar_h),
                m.px(2),
                theme::ACCENT,
            );
        }
        let icon_size = m.px(16);
        let icon = Rect::new(
            row.x + m.px(14),
            row.y + (row.h - icon_size) / 2,
            icon_size,
            icon_size,
        );
        let icon_color = if active {
            theme::ACCENT
        } else if hovered {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        paint_nav_icon(r, screen, icon, icon_color);
        let text_color = if active {
            theme::TEXT
        } else if hovered {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        let role = if active {
            FontRole::BodySemibold
        } else {
            FontRole::Body
        };
        let tx = icon.right() + m.px(12);
        r.text(
            screen.label(),
            Rect::new(tx, row.y, (row.right() - tx - m.px(8)).max(0), row.h),
            role,
            text_color,
            Align::Left,
        );
        self.register(row, action);
    }

    fn paint_screen_header(&mut self, r: &mut Renderer, l: &Layout, title: &str, subtitle: &str) -> i32 {
        let m = l.m;
        let inner = l.inner;
        let head_h = m.px(32);
        r.text(
            title,
            Rect::new(inner.x, inner.y, inner.w, head_h),
            FontRole::Heading,
            theme::TEXT,
            Align::Left,
        );
        let sub_h = m.px(18);
        let sub_y = inner.y + head_h + m.px(2);
        r.text(
            subtitle,
            Rect::new(inner.x, sub_y, inner.w, sub_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        sub_y + sub_h + m.px(10)
    }

    fn paint_home(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let pad = m.px(theme::CARD_PAD);
        let title = self.config.profile_name.clone();
        let version = self.config.version_id.clone();
        let memory = self.config.memory_mb;
        let resolution = self.config.resolution_summary();
        let agent = if self.config.java.agent_enabled {
            "agent on"
        } else {
            "agent off"
        };
        let status_title = self.status_title;
        let status = self.status.clone();
        let tone = self.status_tone;
        let lunar_line = lunar_summary(
            self.lunar_found,
            &self.lunar_defaults,
            &self.paths.lunar_settings,
        );
        let config_line = format!("Config: {}", self.paths.own.display());

        // ---- hero card ----------------------------------------------------
        let hero_h = m.px(238);
        let hero = Rect::new(inner.x, inner.y, inner.w, hero_h.min(inner.h.max(0)));
        self.paint_card(r, hero);

        // Eyebrow.
        let eyebrow_y = hero.y + pad;
        let eyebrow_h = m.px(16);
        r.text(
            &format!("MINECRAFT {}  ·  VANILLA", version.to_uppercase()),
            Rect::new(hero.x + pad, eyebrow_y, hero.w / 2, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );

        // Ready pill (top right).
        let pill_text = "READY";
        let pill_h = m.px(24);
        let pill_w = m.px(14) * 2 + m.px(8) * 2 + r.text_width(pill_text, FontRole::CaptionSemibold);
        let pill = Rect::new(hero.right() - pad - pill_w, eyebrow_y - m.px(4), pill_w, pill_h);
        r.fill_round_rect(pill, pill_h / 2, theme::RAISED);
        let dot_r = m.px(4);
        let dot_cx = pill.x + m.px(12) + dot_r;
        let dot_cy = pill.y + pill.h / 2;
        r.fill_circle(dot_cx, dot_cy, dot_r, theme::SUCCESS);
        r.text(
            pill_text,
            Rect::new(dot_cx + dot_r + m.px(6), pill.y, pill.w, pill.h),
            FontRole::CaptionSemibold,
            theme::TEXT_DIM,
            Align::Left,
        );

        // Profile title.
        let title_y = eyebrow_y + eyebrow_h + m.px(10);
        let title_h = m.px(42);
        r.text(
            &title,
            Rect::new(hero.x + pad, title_y, hero.w - pad * 2, title_h),
            FontRole::Title,
            theme::TEXT,
            Align::Left,
        );

        // Sub line + meta line.
        let sub_y = title_y + title_h + m.px(4);
        let sub_h = m.px(22);
        r.text(
            &format!("Profile {title}  ·  Version {version}  ·  {agent}"),
            Rect::new(hero.x + pad, sub_y, hero.w - pad * 2, sub_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        let meta_y = sub_y + sub_h + m.px(2);
        r.text(
            &format!("Heap {memory} MB  ·  {resolution}"),
            Rect::new(hero.x + pad, meta_y, hero.w - pad * 2, sub_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );

        // Action row: PLAY, version chip, Settings.
        let btn_h = m.px(48);
        let btn_y = hero.bottom() - pad - btn_h;
        let play = Rect::new(hero.x + pad, btn_y, m.px(196), btn_h);
        self.button(r, play, "PLAY", ButtonKind::Primary, FontRole::Brand, Action::Play);
        let chip = Rect::new(play.right() + m.px(12), btn_y, m.px(128), btn_h);
        self.button(
            r,
            chip,
            &format!("{version}  ▾"),
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::VersionChip,
        );
        let settings = Rect::new(chip.right() + m.px(12), btn_y, m.px(120), btn_h);
        self.button(
            r,
            settings,
            "Settings",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::GoSettings,
        );

        // ---- status strip -------------------------------------------------
        let gap = m.px(theme::CARD_GAP);
        let strip_h = m.px(112);
        let strip_y = hero.bottom() + gap;
        let strip = Rect::new(
            inner.x,
            strip_y,
            inner.w,
            strip_h.min((inner.bottom() - strip_y).max(0)),
        );
        self.paint_card(r, strip);

        let sx = strip.x + pad;
        let sy = strip.y + m.px(16);
        let row_h = m.px(22);
        let dot_color = match tone {
            Tone::Idle | Tone::Ok => theme::SUCCESS,
            Tone::Info => theme::ACCENT,
            Tone::Error => theme::DANGER,
        };
        let d_r = m.px(4);
        r.fill_circle(sx + d_r, sy + row_h / 2, d_r, dot_color);
        let title_x = sx + d_r * 2 + m.px(10);
        let title_w = r.text_width(status_title, FontRole::BodySemibold);
        r.text(
            status_title,
            Rect::new(title_x, sy, title_w + m.px(4), row_h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        let msg_x = title_x + title_w + m.px(10);
        let msg_w = (strip.right() - pad - msg_x).max(0);
        r.text(
            &status,
            Rect::new(msg_x, sy, msg_w, row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        // Right-hand session slot (elapsed clock lands with Day 3).
        r.text(
            "no session",
            Rect::new(strip.right() - pad - m.px(120), sy, m.px(120), row_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Right,
        );

        let line2_y = sy + row_h + m.px(8);
        let line_h = m.px(18);
        r.text(
            &lunar_line,
            Rect::new(sx, line2_y, strip.w - pad * 2, line_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        let line3_y = line2_y + line_h + m.px(4);
        r.text(
            &config_line,
            Rect::new(sx, line3_y, strip.w - pad * 2, m.px(20)),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // Footer line under the strip.
        let footer_y = strip.bottom() + m.px(16);
        if footer_y + m.px(18) <= inner.bottom() {
            r.text(
                &format!("{}  ·  pure Win32/GDI  ·  Day 1–2 shell", theme::VERSION_LABEL),
                Rect::new(inner.x + m.px(4), footer_y, inner.w - m.px(8), m.px(18)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
    }

    fn paint_placeholder(&mut self, r: &mut Renderer, l: &Layout, screen: Screen) {
        let m = l.m;
        let inner = l.inner;
        let y = self.paint_screen_header(r, l, screen.label(), screen.subtitle());
        let pad = m.px(theme::CARD_PAD);
        let card_h = m.px(300).min((inner.bottom() - y).max(0));
        let card = Rect::new(inner.x, y, inner.w, card_h);
        self.paint_card(r, card);

        let x = card.x + pad;
        let mut cy = card.y + pad;
        r.text(
            "PLANNED  ·  DAY 3–4",
            Rect::new(x, cy, card.w - pad * 2, m.px(16)),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        cy += m.px(16) + m.px(10);
        r.text(
            screen.placeholder_title(),
            Rect::new(x, cy, card.w - pad * 2, m.px(24)),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        cy += m.px(24) + m.px(10);

        for bullet in screen.placeholder_bullets() {
            let d_r = m.px(3);
            r.fill_circle(x + d_r + m.px(2), cy + m.px(11), d_r, theme::TEXT_MUTED);
            r.text(
                bullet,
                Rect::new(x + m.px(18), cy, card.w - pad * 2 - m.px(18), m.px(22)),
                FontRole::Body,
                theme::TEXT_DIM,
                Align::Left,
            );
            cy += m.px(26);
        }

        if screen == Screen::Logs {
            // Preview of the dark log surface reserved for Mission Control lite.
            cy += m.px(6);
            let log_h = m.px(92);
            if cy + log_h <= card.bottom() - pad {
                let log = Rect::new(x, cy, card.w - pad * 2, log_h);
                r.fill_round_rect(log, m.px(theme::RADIUS_BUTTON), theme::LOG_BG);
                r.stroke_round_rect(log, m.px(theme::RADIUS_BUTTON), theme::BORDER, 1);
                let lines = [
                    "launcher  waiting for Day 3 worker",
                    "game      stdout / stderr stream placeholder",
                    "logs      %APPDATA%\\ojbs\\logs\\",
                ];
                let mut ly = log.y + m.px(12);
                for line in lines {
                    r.text(
                        line,
                        Rect::new(log.x + m.px(14), ly, log.w - m.px(28), m.px(20)),
                        FontRole::Mono,
                        theme::LOG_FG,
                        Align::Left,
                    );
                    ly += m.px(22);
                }
            }
        } else {
            cy += m.px(6);
            r.text(
                "Use the rail to return to Home or Settings in this shell.",
                Rect::new(x, cy, card.w - pad * 2, m.px(18)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
    }

    fn paint_settings(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let pad = m.px(16);

        let memory = self.config.memory_mb;
        let version = self.config.version_id.clone();
        let profile = self.config.profile_name.clone();
        let game_dir = self.config.effective_game_dir();
        let own_path = self.paths.own.display().to_string();
        let lunar_dir = self.paths.lunar_dir.display().to_string();
        let lunar_found = self.lunar_found;
        let lunar_mem = self.lunar_defaults.allocated_memory_mb;

        let mut y = self.paint_screen_header(r, l, "Settings", Screen::Settings.subtitle());

        // ---- GAME card ----------------------------------------------------
        let row_h = m.px(36);
        let eyebrow_h = m.px(16);
        let hint_h = m.px(18);
        let game_h = pad + eyebrow_h + m.px(6) + row_h * 3 + m.px(2) + hint_h + m.px(14);
        let game = Rect::new(inner.x, y, inner.w, game_h);
        self.paint_card(r, game);
        let gx = game.x + pad;
        let gw = game.w - pad * 2;
        let mut gy = game.y + pad;
        r.text(
            "GAME",
            Rect::new(gx, gy, gw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        gy += eyebrow_h + m.px(6);

        // Row 1: Allocated memory with stepper.
        let row1 = Rect::new(gx, gy, gw, row_h);
        r.text(
            "Allocated memory",
            Rect::new(row1.x, row1.y, m.px(200), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        let step = m.px(34);
        let value_w = m.px(112);
        let plus = Rect::new(row1.right() - step, row1.y + (row_h - step) / 2, step, step);
        let minus = Rect::new(
            plus.x - m.px(6) - value_w - m.px(6) - step,
            plus.y,
            step,
            step,
        );
        let value = Rect::new(minus.right() + m.px(6), row1.y, value_w, row_h);
        let can_down = memory > MEMORY_MIN_MB;
        let can_up = memory < MEMORY_MAX_MB;
        self.stepper_button(r, minus, "-", Action::MemoryDown, can_down);
        r.text(
            &format!("{memory} MB"),
            value,
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Center,
        );
        self.stepper_button(r, plus, "+", Action::MemoryUp, can_up);
        gy += row_h;

        // Row 2: Game directory.
        let row2 = Rect::new(gx, gy, gw, row_h);
        r.text(
            "Game directory",
            Rect::new(row2.x, row2.y, m.px(200), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        let val_x = row2.x + m.px(180);
        r.text(
            &game_dir,
            Rect::new(val_x, row2.y, row2.right() - val_x, row_h),
            FontRole::Mono,
            theme::TEXT_DIM,
            Align::Right,
        );
        gy += row_h;

        // Row 3: version / profile.
        let row3 = Rect::new(gx, gy, gw, row_h);
        r.text(
            "Version / profile",
            Rect::new(row3.x, row3.y, m.px(200), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        r.text(
            &format!("{version}  ·  {profile}"),
            Rect::new(val_x, row3.y, row3.right() - val_x, row_h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Right,
        );
        gy += row_h + m.px(2);

        let lunar_mem_text = match lunar_mem {
            Some(mb) => format!("{mb} MB"),
            None => "not found".to_string(),
        };
        r.text(
            &format!(
                "Steps of {MEMORY_STEP_MB} MB ({MEMORY_MIN_MB}–{MEMORY_MAX_MB}). Lunar launcher.json allocatedMemory: {lunar_mem_text} (read-only default)."
            ),
            Rect::new(gx, gy, gw, hint_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // ---- LAUNCHER card ------------------------------------------------
        y = game.bottom() + m.px(10);
        let btn_h = m.px(34);
        let path_h = m.px(18);
        let launcher_h = pad + eyebrow_h + m.px(6) + btn_h + m.px(8) + btn_h + m.px(8) + path_h + m.px(14);
        let launcher = Rect::new(inner.x, y, inner.w, launcher_h);
        self.paint_card(r, launcher);
        let lx = launcher.x + pad;
        let lw = launcher.w - pad * 2;
        let mut ly = launcher.y + pad;
        r.text(
            "LAUNCHER",
            Rect::new(lx, ly, lw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        ly += eyebrow_h + m.px(6);

        let mut bx = lx;
        for (label, action) in [
            ("Open data folder", Action::OpenDataFolder),
            ("Open logs folder", Action::OpenLogsFolder),
            ("Open Lunar folder", Action::OpenLunarFolder),
        ] {
            let w = self.button_width(r, label);
            let rect = Rect::new(bx, ly, w, btn_h);
            self.button(r, rect, label, ButtonKind::Secondary, FontRole::BodySemibold, action);
            bx += w + m.px(8);
        }
        ly += btn_h + m.px(8);

        let reset_label = "Reset from Lunar defaults";
        let rw = self.button_width(r, reset_label);
        let reset = Rect::new(lx, ly, rw, btn_h);
        self.button(
            r,
            reset,
            reset_label,
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::ResetFromLunar,
        );
        let lunar_state = if lunar_found {
            "Lunar folder found — read-only"
        } else {
            "Lunar folder not found — built-in defaults"
        };
        let state_x = reset.right() + m.px(12);
        r.text(
            lunar_state,
            Rect::new(state_x, ly, (launcher.right() - pad - state_x).max(0), btn_h),
            FontRole::Caption,
            if lunar_found { theme::SUCCESS } else { theme::TEXT_MUTED },
            Align::Left,
        );
        ly += btn_h + m.px(8);

        r.text(
            &own_path,
            Rect::new(lx, ly, lw, path_h),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // ---- ABOUT card ---------------------------------------------------
        y = launcher.bottom() + m.px(10);
        let line_h = m.px(20);
        let about_h = pad + eyebrow_h + m.px(6) + line_h * 2 + m.px(14);
        let about = Rect::new(inner.x, y, inner.w, about_h);
        self.paint_card(r, about);
        let ax = about.x + pad;
        let aw = about.w - pad * 2;
        let mut ay = about.y + pad;
        r.text(
            "ABOUT",
            Rect::new(ax, ay, aw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        ay += eyebrow_h + m.px(6);
        r.text(
            &format!(
                "{}  ·  pure Win32/GDI (windows 0.58)  ·  Minecraft {version}  ·  profile {profile}",
                theme::VERSION_LABEL
            ),
            Rect::new(ax, ay, aw, line_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        ay += line_h;
        let scale_pct = (m.scale() * 100.0).round() as i32;
        let lunar_about = if lunar_found {
            format!("found at {lunar_dir}")
        } else {
            "not found".to_string()
        };
        r.text(
            &format!(
                "Client {}×{} px at {} DPI ({}%)  ·  Lunar: {}",
                l.w, l.h, m.dpi(), scale_pct, lunar_about
            ),
            Rect::new(ax, ay, aw, line_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
    }

    fn stepper_button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        glyph: &str,
        action: Action,
        enabled: bool,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = if enabled {
            self.button_state(action)
        } else {
            (false, false)
        };
        let bg = if !enabled {
            theme::PANEL
        } else if pressed {
            theme::RAISED
        } else if hovered {
            theme::HOVER
        } else {
            theme::RAISED
        };
        let fg = if !enabled {
            theme::TEXT_MUTED
        } else {
            theme::TEXT
        };
        let radius = m.px(theme::RADIUS_BUTTON);
        r.fill_round_rect(rect, radius, bg);
        r.stroke_round_rect(rect, radius, theme::BORDER, 1);
        r.text(glyph, rect, FontRole::Brand, fg, Align::Center);
        if enabled {
            self.register(rect, action);
        }
    }
}

/// One memory-stepper click, clamped to the supported range.
pub fn step_memory(current: u32, delta: i32) -> u32 {
    let next = current as i64 + delta as i64;
    next.clamp(MEMORY_MIN_MB as i64, MEMORY_MAX_MB as i64) as u32
}

fn lunar_summary(found: bool, lunar: &LunarLauncherSettings, path: &std::path::Path) -> String {
    if !found {
        return format!(
            "Lunar launcher.json not found at {} — using built-in defaults (2048 MB).",
            path.display()
        );
    }
    let mem = lunar
        .allocated_memory_mb
        .map(|mb| format!("{mb} MB"))
        .unwrap_or_else(|| "unset".to_string());
    let dir = lunar
        .game_directory
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unset".to_string());
    format!("Lunar defaults (read-only): allocatedMemory {mem}  ·  gameDirectory {dir}")
}

/// Small geometric rail glyphs, drawn inside `r` (16 DIP square) with `color`.
fn paint_nav_icon(r: &mut Renderer, screen: Screen, rect: Rect, color: COLORREF) {
    let m = r.metrics();
    let t = m.px(2).max(1);
    let x = rect.x;
    let y = rect.y;
    let w = rect.w;
    let h = rect.h;
    match screen {
        Screen::Home => {
            // Outline body + inner door.
            r.stroke_round_rect(rect, m.px(4), color, t);
            let inset = m.px(5);
            r.fill_round_rect(
                Rect::new(x + inset, y + inset + m.px(2), w - inset * 2, h - inset * 2 - m.px(2)),
                m.px(2),
                color,
            );
        }
        Screen::Profiles => {
            // Three list bars with a leading dot on the first.
            let bar_h = t.max(m.px(2));
            let rows = [0.28, 0.5, 0.74];
            for (i, frac) in rows.iter().enumerate() {
                let by = y + (h as f32 * frac) as i32 - bar_h / 2;
                let start = if i == 0 { x + m.px(5) } else { x };
                if i == 0 {
                    r.fill_circle(x + m.px(2), by + bar_h / 2, m.px(2).max(1), color);
                }
                r.fill_round_rect(
                    Rect::new(start, by, (x + w - start).max(0), bar_h),
                    bar_h / 2,
                    color,
                );
            }
        }
        Screen::Servers => {
            // Two stacked server slabs.
            let slab_h = m.px(6);
            let gap = m.px(2);
            for i in 0..2 {
                let sy = y + i * (slab_h + gap) + m.px(1);
                let slab = Rect::new(x, sy, w, slab_h);
                r.stroke_round_rect(slab, m.px(2), color, 1);
                r.fill_circle(x + m.px(4), sy + slab_h / 2, m.px(2).max(1), color);
            }
        }
        Screen::Logs => {
            // Bullet + line rows.
            let bar_h = t.max(m.px(2));
            for i in 0..3 {
                let cy = y + m.px(2) + i * ((h - m.px(4)) / 2);
                r.fill_circle(x + m.px(2), cy, m.px(2).max(1), color);
                r.fill_round_rect(
                    Rect::new(x + m.px(6), cy - bar_h / 2, (w - m.px(6)).max(0), bar_h),
                    bar_h / 2,
                    color,
                );
            }
        }
        Screen::Settings => {
            // Ring with a hub.
            let cx = x + w / 2;
            let cy = y + h / 2;
            let rad = w.min(h) / 2;
            r.stroke_circle(cx, cy, rad - t.max(1) / 2, color, t);
            r.fill_circle(cx, cy, m.px(3).max(1), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::config::{ConfigPaths, GuiConfig};
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-app-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_paths(root: &Path) -> ConfigPaths {
        let lunar_dir = root.join("lunar");
        ConfigPaths {
            own: root.join("appdata").join("ojbs").join("launcher.json"),
            data_dir: root.join("appdata").join("ojbs"),
            logs_dir: root.join("appdata").join("ojbs").join("logs"),
            lunar_settings: crate::profile::launcher_settings_path(&lunar_dir),
            lunar_dir,
        }
    }

    fn write_lunar(paths: &ConfigPaths, memory: u32, game_dir: &str) {
        let settings = paths.lunar_settings.parent().unwrap();
        std::fs::create_dir_all(settings).unwrap();
        let doc = serde_json::json!({
            "settings": { "allocatedMemory": memory, "gameDirectory": game_dir }
        });
        std::fs::write(&paths.lunar_settings, serde_json::to_vec(&doc).unwrap()).unwrap();
    }

    #[test]
    fn screen_metadata_is_complete() {
        assert_eq!(Screen::TOP.len(), 4);
        assert_eq!(Screen::TOP[0], Screen::Home);
        for s in [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs, Screen::Settings] {
            assert!(!s.label().is_empty());
            assert!(!s.subtitle().is_empty());
        }
        assert!(Screen::Profiles.placeholder_bullets().len() >= 3);
        assert!(Screen::Servers.placeholder_bullets().len() >= 3);
        assert!(Screen::Logs.placeholder_bullets().len() >= 3);
    }

    #[test]
    fn step_memory_clamps_and_steps() {
        assert_eq!(step_memory(3072, 256), 3328);
        assert_eq!(step_memory(3072, -256), 2816);
        assert_eq!(step_memory(MEMORY_MIN_MB, -256), MEMORY_MIN_MB);
        assert_eq!(step_memory(MEMORY_MAX_MB, 256), MEMORY_MAX_MB);
        assert_eq!(step_memory(MEMORY_MIN_MB, 0), MEMORY_MIN_MB);
    }

    #[test]
    fn app_starts_on_home_with_lunar_defaults_and_nav_switches() {
        let root = TempRoot::new("nav");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(app.config.memory_mb, 3072);
        assert_eq!(app.status_tone, Tone::Idle);
        assert!(!paths.own.exists());

        app.perform(Action::Nav(Screen::Profiles));
        assert_eq!(app.screen, Screen::Profiles);
        app.perform(Action::GoSettings);
        assert_eq!(app.screen, Screen::Settings);
        app.perform(Action::Nav(Screen::Logs));
        assert_eq!(app.screen, Screen::Logs);
    }

    #[test]
    fn memory_stepper_persists_own_config_only() {
        let root = TempRoot::new("mem");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let lunar_before = std::fs::read(&paths.lunar_settings).unwrap();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::MemoryUp);
        assert_eq!(app.config.memory_mb, 3328);
        assert_eq!(app.status_tone, Tone::Ok);
        assert!(paths.own.is_file());
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, 3328);
        assert_eq!(saved.game_dir, r"C:\mc");

        app.perform(Action::MemoryDown);
        app.perform(Action::MemoryDown);
        assert_eq!(app.config.memory_mb, 2816);
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).memory_mb,
            2816
        );
        assert_eq!(
            std::fs::read(&paths.lunar_settings).unwrap(),
            lunar_before,
            "Lunar launcher.json is read-only"
        );
    }

    #[test]
    fn reset_restores_lunar_defaults_and_saves() {
        let root = TempRoot::new("reset");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let mut cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        cfg.memory_mb = 8192;
        cfg.game_dir = r"D:\other".to_string();
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::ResetFromLunar);
        assert_eq!(app.config.memory_mb, 3072);
        assert_eq!(app.config.game_dir, r"C:\mc");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, 3072);
        assert_eq!(saved.game_dir, r"C:\mc");
    }

    #[test]
    fn placeholders_report_status_and_folders_queue_external_opens() {
        let root = TempRoot::new("ext");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::Play);
        assert_eq!(app.status_title, "Day 3");
        assert_eq!(app.status_tone, Tone::Info);
        assert!(app.take_external().is_empty());

        app.perform(Action::OpenLogsFolder);
        assert!(paths.logs_dir.is_dir(), "logs folder created on demand");
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(paths.logs_dir.clone())]
        );
        assert!(app.take_external().is_empty());

        // Lunar folder missing -> error, nothing queued.
        app.perform(Action::OpenLunarFolder);
        assert_eq!(app.status_tone, Tone::Error);
        assert!(app.take_external().is_empty());

        // Lunar folder present (fixture) -> queued read-only open.
        write_lunar(&paths, 2048, r"C:\mc");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        app.perform(Action::OpenLunarFolder);
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(paths.lunar_dir.clone())]
        );
    }

    #[test]
    fn config_paths_discover_keeps_lunar_paths_separate() {
        let paths = ConfigPaths::discover();
        assert_eq!(paths.own, paths.data_dir.join("launcher.json"));
        assert!(paths.own != paths.lunar_settings);
        assert!(paths.lunar_dir.ends_with(".lunarclient"));
        assert_eq!(paths.lunar_settings, paths.lunar_dir.join("settings").join("launcher.json"));
    }
}
