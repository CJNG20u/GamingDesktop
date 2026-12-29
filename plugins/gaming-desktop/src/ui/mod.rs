//! The interface: what is on the screen, where the focus is, and what a press does. It draws on a `Canvas` and answers with
//! `Effect`s; the window (win.rs) carries them out. So everything here also runs without a window, in tests and screenshots.
pub mod nav;
mod audio_page;
mod boost_tile;
pub mod boost_page;
mod weather_page;
pub use audio_page::SoundAct;
mod chrome;
mod guide;
pub use guide::guide_size;
mod input;
mod offers;
mod pages;
mod power_menu;
mod stats;
pub use power_menu::PowerAct;
mod taskbar;
mod updates_page;
#[cfg(test)]
mod tests;

use crate::{art::{self, Loader}, gfx::*, model::*, settings::*, system};
use nav::R;
use std::{cell::Cell, collections::HashMap, time::Instant};

pub const BG: Color = rgb(0x0e0f11);
pub const SIDE: Color = rgb(0x141518);
pub const PANEL: Color = rgb(0x1a1c20);
pub const RAISED: Color = rgb(0x24272c);
pub const WHITE: Color = rgb(0xffffff);
pub const TEXT: Color = rgb(0xf3f4f6);
pub const DIM: Color = rgb(0xa1a6ae);
pub const FAINT: Color = rgb(0x868c95);
pub const ACCENT: Color = rgb(0x3fb56b);
pub const EDGE: Color = Color(0xffffff, 0.08);
pub const SIDEBAR: f32 = 268.0;
/// What the taskbar covers at the bottom.
pub const BAR: f32 = 78.0;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Page { Discover, Library, Apps, Settings, Audio, Boost, Weather, Search, Updates, Game(String) }

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Go(Page), Drawer, Back, Play(String), Favorite(String), Folder(String), Manage(String), Remove(String),
    RunApp(String), RemoveApp(String), Add { game: bool }, Scan, Desktop, Search, ClearSearch, Key(char), Platform(Option<Platform>), Favorites, Installed, Sort,
    Set(usize), Window(isize), Slide(u32, bool), Hero(usize), Volume(i32), Gaming, CloseGuide, GameBar, Update(UpdateAct), Speed, Boost, ChooseBoost, StartBoost, PickApp(&'static str), PickService(usize), PickPlace(usize), ForgetPlace, Degrees, WeatherCredit, Offer(String), Pin(String), Network, Sound(SoundAct), SoundSettings, Power(PowerAct),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum UpdateAct { Start, Look, Pick(String), Install, Cancel, Restart, Windows }

/// What the window has to do for a press.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect { Launch { id: Option<String>, name: String, what: Launch }, Desktop, Gaming, CloseGuide, Folder(std::path::PathBuf), Pick { game: bool }, Scan, Save, Hotkey, Window(isize), HomeButton, LookForUpdates, InstallUpdates(Vec<String>), CancelUpdates, Restart, Speed(bool), Boost(bool), LookForChoices, Mute { mic: bool }, Level { mic: bool, to: i32 }, Device(String), Replace(bool), Lock, TurnOff }

#[derive(Clone)]
pub struct Hit { pub r: R, pub clip: R, pub act: Act, pub sec: u32, pub lane: Option<u32>, pub page: bool }
pub type Id = (u32, Act);

/// The items of one window, as drawn last, and what the pointer and the controller are on.
#[derive(Default)]
pub struct View { pub hits: Vec<Hit>, pub focus: Option<Id>, pub hover: Option<Id>, glow: HashMap<Id, f32> }

#[derive(Clone, Copy, Default)]
pub struct Scroll { pub at: f32, pub to: f32, pub max: f32 }

#[derive(Clone)]
pub struct AppRow { pub name: String, pub row: String, pub manual: bool }

struct Shown { bitmap: Option<Bitmap>, icon: bool, used: u64, since: Instant }

pub struct Ui {
    pub s: Settings,
    /// Windows starts us at sign-in instead of its desktop.
    pub replaces: bool,
    pub games: Vec<Game>,
    pub apps: Vec<AppRow>,
    pub drives: Vec<system::Drive>,
    pub windows: Vec<system::Win>,
    pub clock: (String, String),
    /// Playback and the microphone.
    pub sound: [system::Sound; 2],
    /// The slider the pointer holds; true = the microphone's.
    held: Option<bool>,
    pub net: system::Net,
    /// The apps pinned to the Windows taskbar.
    pub pins: Vec<system::Pin>,
    pub page: Page,
    before: Vec<Page>,
    pub query: String,
    offers: offers::Offers,
    platform: Option<Platform>,
    favorites: bool,
    hero: usize,
    scroll: Scroll,
    lanes: HashMap<u32, Scroll>,
    pub scanning: bool,
    pub scanned: bool,
    pub note: Option<(String, Instant)>,
    pub updates: updates_page::Updates,
    pub perf: stats::Perf,
    pub speed: stats::Speed,
    pub boost: boost_tile::Boost,
    pub weather: weather_page::Weather,
    /// What Gaming Mode could stop; None until it was looked for.
    choices: Option<boost_page::Choices>,
    pub view: View,
    pub guide: View,
    /// The controller or the keys were used last: show the ring, not the hover.
    pub pad: bool,
    pub controller: bool,
    pub home_button: bool,
    /// The guide window is up: a page chosen there also brings gaming mode back.
    pub guide_open: bool,
    /// Gaming mode is on the screen (the guide can be opened over either mode).
    pub gaming: bool,
    pub mouse: (f32, f32),
    /// The last pointer position Windows told, and whether it was over the guide.
    pointed: (f32, f32, bool),
    bar: f32,
    /// Where the taskbar was drawn, and the item the controller left for it.
    dock: R,
    left: Option<Id>,
    /// The power menu is open, and what the controller was on before.
    power: bool,
    under: Option<Id>,
    enter: f32,
    pub loader: Loader,
    shown: HashMap<art::Key, Shown>,
    frame: u64,
    last: Instant,
    dt: f32,
    pub width: f32,
    pub height: f32,
    busy: Cell<bool>,
    in_guide: bool,
    lane: Option<u32>,
    clip: R,
    paged: bool,
}

pub struct Look { pub hot: f32, pub focus: bool }

impl Ui {
    pub fn new(s: Settings, loader: Loader) -> Ui {
        Ui {
            s, replaces: false, loader, games: vec![], apps: vec![], drives: system::drives(), windows: vec![], clock: system::clock(), sound: Default::default(), held: None, net: Default::default(), pins: vec![], page: Page::Discover, before: vec![], query: String::new(), offers: Default::default(),
            platform: None, favorites: false, hero: 0, scroll: Scroll::default(), lanes: HashMap::new(), scanning: false, scanned: false, note: None, updates: Default::default(), perf: Default::default(), speed: Default::default(), boost: Default::default(), choices: None, weather: Default::default(), view: View::default(), guide: View::default(),
            pad: false, controller: false, home_button: false, guide_open: false, gaming: false, mouse: (-1.0, -1.0), pointed: (-1.0, -1.0, false), bar: 1.0, dock: R::default(), left: None, power: false, under: None, enter: 1.0, shown: HashMap::new(), frame: 0, last: Instant::now(), dt: 0.0, width: 1920.0, height: 1080.0,
            busy: Cell::new(false), in_guide: false, lane: None, clip: R::default(), paged: false,
        }
    }

    pub fn game(&self, id: &str) -> Option<&Game> { self.games.iter().find(|g| g.id == id) }
    pub fn say(&mut self, t: impl Into<String>) { self.note = Some((t.into(), Instant::now())) }
    /// Something is still moving: draw another frame.
    pub fn moving(&self) -> bool { self.busy.get() }
    /// A message is on the screen that has to go away by itself.
    pub fn waiting(&self) -> bool { self.note.is_some() }
    pub fn pictures_ready(&self) -> bool { self.loader.idle(self.shown.len()) }

    fn animated(&self) -> bool { self.s.animations && winrust_common::motion::enabled() }

    /// `v` a step nearer to `to`; asks for another frame until it is there.
    fn toward(&self, v: f32, to: f32, speed: f32, close: f32) -> f32 {
        if !self.animated() || (v - to).abs() <= close { return to }
        self.busy.set(true);
        v + (to - v) * (1.0 - (-self.dt * speed).exp())
    }

    // ---------- one frame ----------

    pub fn draw(&mut self, c: &Canvas, w: f32, h: f32) {
        self.begin(c, false);
        (self.width, self.height) = (w, h);
        if self.note.as_ref().is_some_and(|n| n.1.elapsed().as_secs() >= 5) { self.note = None }
        c.clear(BG);
        self.enter = self.toward(self.enter, 1.0, 11.0, 0.004);
        self.scroll.at = self.toward(self.scroll.at, self.scroll.to, 16.0, 0.4);
        self.page(c, R::new(SIDEBAR, 0.0, w - SIDEBAR, h));
        self.sidebar(c, R::new(0.0, 0.0, SIDEBAR, h));
        self.taskbar(c);
        self.power_menu(c);
        self.message(c);
        self.end();
    }

    fn begin(&mut self, c: &Canvas, guide: bool) {
        self.dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        self.busy.set(false);
        self.frame += 1;
        self.in_guide = guide;
        (self.lane, self.paged) = (None, false);
        self.view_mut().hits.clear();
        while let Ok(d) = self.loader.done.try_recv() {
            let bitmap = d.pixels.as_ref().and_then(|p| c.upload(p));
            self.shown.insert(d.key, Shown { bitmap, icon: d.icon, used: self.frame, since: Instant::now() });
        }
    }

    fn end(&mut self) {
        // the longest unseen pictures go once there are many: a big library does not stay in memory
        if self.shown.len() > 140 {
            let old = self.frame.saturating_sub(240);
            self.shown.retain(|_, s| s.used >= old);
            self.loader.forget();
            // forget() allows asking again; what is still shown must not be loaded twice
            let keep: Vec<_> = self.shown.keys().cloned().collect();
            self.loader.keep(keep);
        }
        let (dt, animated, pad, busy) = (self.dt, self.animated(), self.pad, &self.busy);
        let v = if self.in_guide { &mut self.guide } else { &mut self.view };
        let on = if pad { v.focus.clone() } else { v.hover.clone() };
        if let Some(id) = &on { v.glow.entry(id.clone()).or_insert(0.0); }
        v.glow.retain(|id, g| {
            let to = if on.as_ref() == Some(id) { 1.0 } else { 0.0 };
            if (*g - to).abs() > 0.01 && animated { *g += (to - *g) * (1.0 - (-dt * 18.0).exp()); busy.set(true) } else if *g != to { *g = to; busy.set(true) }
            *g > 0.0
        });
    }

    fn view_mut(&mut self) -> &mut View { if self.in_guide { &mut self.guide } else { &mut self.view } }

    /// Makes `r` something to click and to land on. `sec` tells the same game apart in two rows.
    fn hit(&mut self, r: R, sec: u32, act: Act) -> Look {
        let hit = Hit { r, clip: self.clip, act: act.clone(), sec, lane: self.lane, page: self.paged };
        let pad = self.pad;
        let v = self.view_mut();
        v.hits.push(hit);
        let id = (sec, act);
        Look { hot: v.glow.get(&id).copied().unwrap_or(0.0), focus: pad && v.focus.as_ref() == Some(&id) }
    }

    /// The white frame round the item the controller is on.
    fn ring(&self, c: &Canvas, r: R, k: f32, l: &Look) { if l.focus { c.line(r.grow(5.0), k + 5.0, WHITE.a(0.35 + 0.65 * l.hot), 3.0) } }

    /// Throws the pictures away: the window is hidden, or its scale changed.
    pub fn drop_pictures(&mut self) { self.shown.clear(); self.loader.forget() }

    // ---------- pieces used on several pages ----------

    /// A picture for `r`, asked for in exactly its size on the screen. Fades in when it arrives. False = nothing (yet).
    fn picture(&mut self, c: &Canvas, id: &str, art: &Art, r: R, k: f32, zoom: f32, focus: f32) -> bool {
        let Some((b, icon, a)) = self.bitmap(c, id, art, r) else { return false };
        if icon {
            let side = (r.w.min(r.h) * 0.5).min(128.0);
            c.image(&b, R::new(r.x + (r.w - side) / 2.0, r.y + (r.h - side) / 2.0, side, side), 0.0, a, 1.0, 0.5);
        } else { c.image(&b, r, k, a, zoom, focus) }
        !icon
    }

    fn bitmap(&mut self, c: &Canvas, id: &str, art: &Art, r: R) -> Option<(Bitmap, bool, f32)> {
        let px = |v: f32| (v * c.scale).round().max(1.0) as u32;
        let key = art::Key { id: id.to_string(), w: px(r.w), h: px(r.h) };
        let frame = self.frame;
        let Some(s) = self.shown.get_mut(&key) else { self.loader.ask(&key, art); return None };
        s.used = frame;
        let (b, icon, age) = (s.bitmap.clone()?, s.icon, s.since.elapsed().as_secs_f32());
        let a = if self.animated() { (age / 0.22).min(1.0) } else { 1.0 };
        if a < 1.0 { self.busy.set(true) }
        Some((b, icon, a))
    }

    fn button(&mut self, c: &Canvas, r: R, sec: u32, act: Act, icon: Option<char>, label: &str, strong: bool) {
        let l = self.hit(r, sec, act);
        let k = 10.0;
        if strong { c.fill(r, k, rgb(0xf4f5f6).to(WHITE, l.hot)) } else { c.fill(r, k, WHITE.a(0.09 + 0.09 * l.hot)); c.line(r, k, EDGE, 1.0) }
        let ink = if strong { rgb(0x101113) } else { TEXT };
        let f = semibold(16);
        let (iw, tw) = (if icon.is_some() { if label.is_empty() { 20.0 } else { 30.0 } } else { 0.0 }, c.g.text_width(label, f));
        let x = r.x + (r.w - iw - tw) / 2.0;
        if let Some(i) = icon { c.icon(i, R::new(x, r.y, 20.0, r.h), 18, ink) }
        c.text(label, R::new(x + iw, r.y, tw + 2.0, r.h), f, ink, Align::Left);
        self.ring(c, r, k, &l);
    }
    /// As wide as its text; returns where the next one starts.
    fn button_at(&mut self, c: &Canvas, x: f32, y: f32, sec: u32, act: Act, icon: Option<char>, label: &str, strong: bool) -> f32 {
        let w = c.g.text_width(label, semibold(16)) + if icon.is_some() { 30.0 } else { 0.0 } + if label.is_empty() { 18.0 } else { 44.0 };
        self.button(c, R::new(x, y, w, 48.0), sec, act, icon, label, strong);
        x + w + 12.0
    }

    fn card(&mut self, c: &Canvas, g: &Game, r: R, sec: u32) {
        if r.x > self.clip.right() + 300.0 || r.right() < self.clip.x - 300.0 || r.y > self.clip.bottom() || r.bottom() < self.clip.y {
            self.hit(r, sec, Act::Go(Page::Game(g.id.clone()))); // off the screen: the controller can still go there
            return;
        }
        let l = self.hit(r, sec, Act::Go(Page::Game(g.id.clone())));
        let k = 10.0;
        let cover = R::new(r.x, r.y, r.w, r.h - 56.0);
        c.fade(cover, k, &[(0.0, RAISED), (1.0, PANEL)], false);
        self.picture(c, &format!("{}#cover", g.id), &g.cover, cover, k, 1.0 + 0.04 * l.hot, 0.5);
        if !g.installed {
            c.fill(cover, k, BG.a(0.45));
            let b = R::new(cover.x + 10.0, cover.bottom() - 38.0, cover.w - 20.0, 28.0);
            c.fill(b, 7.0, BG.a(0.82));
            c.text("Not installed", b, semibold(13), TEXT, Align::Center);
        }
        if self.s.is_favorite(&g.id) {
            c.dot(cover.right() - 22.0, cover.y + 22.0, 14.0, BG.a(0.75));
            c.icon('\u{eb52}', R::new(cover.right() - 36.0, cover.y + 8.0, 28.0, 28.0), 14, WHITE);
        }
        c.line(cover, k, WHITE.a(0.08 + 0.5 * l.hot), 1.0 + l.hot);
        self.ring(c, cover, k, &l);
        c.text(&g.name, R::new(r.x + 2.0, cover.bottom() + 8.0, r.w - 4.0, 24.0), semibold(16), TEXT, Align::Left);
        c.text(&ago_text(g.last_played, now()), R::new(r.x + 2.0, cover.bottom() + 31.0, r.w - 4.0, 20.0), regular(14), DIM, Align::Left);
    }

    fn app_tile(&mut self, c: &Canvas, a: &AppRow, r: R, sec: u32) {
        let l = self.hit(r, sec, Act::RunApp(a.row.clone()));
        if r.y > self.clip.bottom() || r.bottom() < self.clip.y { return }
        c.fill(r, 10.0, PANEL.to(RAISED, l.hot));
        c.line(r, 10.0, EDGE, 1.0);
        let side = R::new(r.x + 16.0, r.y + (r.h - 36.0) / 2.0, 36.0, 36.0);
        let art = Art { icon: Some(a.row.clone()), ..Default::default() };
        if let Some((b, _, alpha)) = self.bitmap(c, &a.row, &art, side) { c.image(&b, side, 0.0, alpha, 1.0, 0.5) }
        c.text(&a.name, R::new(r.x + 66.0, r.y, r.w - 80.0, r.h), semibold(15), TEXT, Align::Left);
        self.ring(c, r, 10.0, &l);
    }
}
