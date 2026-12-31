//! The interface: what is on the screen, where the focus is, and what a press does. It draws on a `Canvas` and answers with
//! `Effect`s; the window (win.rs) carries them out. So everything here also runs without a window, in tests and screenshots.
pub mod nav;
mod audio_page;
mod boost_tile;
pub mod boost_page;
mod weather_page;
pub use audio_page::SoundAct;
mod discover;
mod guide;
mod look_page;
pub use look_page::LookAct;
mod panels;
mod perf_page;
mod pieces;
pub mod popup;
pub use popup::PowerAct;
mod scene;
mod settings_page;
mod top;
pub use guide::guide_size;
mod input;
mod offers;
mod pages;
mod stats;
mod taskbar;
mod updates_page;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod console_tests;

use crate::{art::{self, Loader}, gfx::*, library::Launcher, look::{self, accent, bg, panel, raised}, model::*, pad::Battery, settings::*, system};
use nav::R;
use std::{cell::Cell, collections::HashMap, time::Instant};

pub const WHITE: Color = rgb(0xffffff);
pub const TEXT: Color = rgb(0xf3f4f6);
pub const DIM: Color = rgb(0xa1a6ae);
pub const FAINT: Color = rgb(0x868c95);
pub const EDGE: Color = Color(0xffffff, 0.10);
/// The star on a tile: for the pointer. The controller has X for it, and the options.
pub const STAR: u32 = 21;
/// What the taskbar covers at the bottom.
pub const BAR: f32 = 78.0;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Page { Discover, Library, Apps, Settings, Audio, Boost, Weather, Search, Updates, Perf, Look, Platforms, Game(String) }

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Go(Page), Drawer, Back, Play(String), Favorite(String), Folder(String), Manage(String), Remove(String),
    RunApp(String), RemoveApp(String), Add { game: bool }, Scan, Desktop, Search, ClearSearch, Key(char), Platform(Option<Platform>), Favorites, Installed, Sort,
    Set(usize), Window(isize), Slide(u32, bool), Open(popup::Popup), Shut, ClearLog, Bluetooth, Look(LookAct), Launcher(usize), Volume(i32), Gaming, CloseGuide, GameBar, Update(UpdateAct), Speed, Boost, ChooseBoost, StartBoost, PickApp(&'static str), PickService(usize), PickPlace(usize), ForgetPlace, Degrees, WeatherCredit, Offer(String), Pin(String), Network, Sound(SoundAct), SoundSettings, Power(PowerAct),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum UpdateAct { Start, Look, Pick(String), Install, Cancel, Restart, Windows }

/// What the window has to do for a press.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect { Launch { id: Option<String>, name: String, what: Launch }, Desktop, Gaming, CloseGuide, Folder(std::path::PathBuf), Pick { game: bool }, Scan, Save, Hotkey, Window(isize), HomeButton, LookForUpdates, InstallUpdates(Vec<String>), CancelUpdates, Restart, Speed(bool), Boost(bool), LookForChoices, Mute { mic: bool }, Level { mic: bool, to: i32 }, Device(String), Replace(bool), Lock, Sleep, TurnOff, SignOut, PickPicture }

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
    /// The game Discover is about, how far each tile has grown, and the picture behind it all.
    chosen: Option<String>,
    grown: HashMap<String, f32>,
    scene: scene::Scene,
    pub launchers: Vec<Launcher>,
    /// The person's name and picture.
    pub user: (String, Art),
    scroll: Scroll,
    lanes: HashMap<u32, Scroll>,
    pub scanning: bool,
    pub scanned: bool,
    pub note: Option<(String, Instant)>,
    /// What was said, with the time, for the bell.
    log: Vec<(String, String)>,
    unread: bool,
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
    /// Of these two it was the keys.
    pub keys: bool,
    pub controller: bool,
    pub battery: Option<Battery>,
    pub home_button: bool,
    /// The guide window is up: a page chosen there also brings gaming mode back.
    pub guide_open: bool,
    guide_view: guide::View_,
    /// Gaming mode is on the screen (the guide can be opened over either mode).
    pub gaming: bool,
    pub mouse: (f32, f32),
    /// The last pointer position Windows told, and whether it was over the guide.
    pointed: (f32, f32, bool),
    bar: f32,
    /// Where the taskbar was drawn, and the item the controller left for it.
    dock: R,
    left: Option<Id>,
    /// The Windows key brought the taskbar: it stays while the pointer is on its way there.
    called: bool,
    /// The small panel that is open, how far it has come in, and what the controller was on before.
    popup: Option<popup::Popup>,
    risen: f32,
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
            platform: None, favorites: false, chosen: None, grown: HashMap::new(), scene: Default::default(), launchers: vec![], user: Default::default(), log: vec![], unread: false, scroll: Scroll::default(), lanes: HashMap::new(), scanning: false, scanned: false, note: None, updates: Default::default(), perf: Default::default(), speed: Default::default(), boost: Default::default(), choices: None, weather: Default::default(), view: View::default(), guide: View::default(),
            pad: false, keys: false, controller: false, battery: None, guide_view: Default::default(), home_button: false, guide_open: false, gaming: false, mouse: (-1.0, -1.0), pointed: (-1.0, -1.0, false), bar: 0.0, dock: R::default(), left: None, called: false, popup: None, risen: 0.0, under: None, enter: 1.0, shown: HashMap::new(), frame: 0, last: Instant::now(), dt: 0.0, width: 1920.0, height: 1080.0,
            busy: Cell::new(false), in_guide: false, lane: None, clip: R::default(), paged: false,
        }
    }

    pub fn game(&self, id: &str) -> Option<&Game> { self.games.iter().find(|g| g.id == id) }
    pub fn say(&mut self, t: impl Into<String>) {
        let t = t.into();
        // what is only under way is no news afterwards
        if !t.ends_with('…') {
            if self.log.len() >= 20 { self.log.remove(0); }
            self.log.push((t.clone(), self.clock.0.clone()));
            self.unread = true;
        }
        self.note = Some((t, Instant::now()));
    }
    /// The controller itself was used last, not the keys.
    fn padded(&self) -> bool { self.pad && !self.keys }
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
        c.clear(bg());
        self.enter = self.toward(self.enter, 1.0, 11.0, 0.004);
        self.scroll.at = self.toward(self.scroll.at, self.scroll.to, 16.0, 0.4);
        self.clip = R::new(0.0, 0.0, w, h);
        self.scene(c);
        self.page(c);
        self.panels(c);
        self.top_bar(c);
        self.taskbar(c);
        self.popup(c);
        self.message(c);
        self.end();
    }

    fn begin(&mut self, c: &Canvas, guide: bool) {
        self.dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        self.busy.set(false);
        look::choose(self.s.theme, self.s.accent);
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

    /// The glowing frame round the item the controller is on.
    fn ring(&self, c: &Canvas, r: R, k: f32, l: &Look) { if l.focus { self.glow(c, r.grow(4.0), k + 4.0, 0.35 + 0.65 * l.hot) } }

    /// Throws the pictures away: the window is hidden, or its scale changed.
    pub fn drop_pictures(&mut self) { self.shown.clear(); self.loader.forget() }
}
