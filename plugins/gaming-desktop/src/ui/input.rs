//! What the pointer, the keys and the controller do.
use super::*;
use crate::pad::Button;
use nav::Dir;

impl Ui {
    /// The pointer moved. True when something under it changed.
    pub fn point(&mut self, x: f32, y: f32, guide: bool) -> bool {
        // Windows repeats the last position whenever windows change: that must not take the focus ring from the controller
        if std::mem::replace(&mut self.pointed, (x, y, guide)) == (x, y, guide) { return false }
        self.over(x, y, guide)
    }

    fn over(&mut self, x: f32, y: f32, guide: bool) -> bool {
        let was = std::mem::replace(&mut self.pad, false);
        if !guide { self.mouse = (x, y) }
        // the page goes on under the taskbar, but is not reached through it
        let bar = !guide && !self.power && self.dock.has(x, y);
        let v = if guide { &mut self.guide } else { &mut self.view };
        let on = v.hits.iter().rev().filter(|h| !bar || h.sec == super::taskbar::SEC_BAR).find(|h| h.r.cut(h.clip).has(x, y)).map(|h| (h.sec, h.act.clone()));
        let changed = on != v.hover || was || (!guide && self.s.hide_bar);
        v.hover = on;
        changed
    }

    pub fn click(&mut self, x: f32, y: f32, guide: bool) -> Vec<Effect> {
        self.over(x, y, guide);
        if !guide && self.beside_power(x, y) { self.close_power(); return vec![] }
        let v = if guide { &self.guide } else { &self.view };
        v.hover.clone().map_or(vec![], |(_, a)| self.act(a))
    }

    /// The wheel: the page, or the row under the pointer when turned sideways (or with Shift).
    pub fn wheel(&mut self, by: f32, sideways: bool) {
        if self.power { return }
        if sideways {
            let (x, y) = self.mouse;
            let lane = self.view.hits.iter().find(|h| h.lane.is_some() && y >= h.clip.y && y < h.clip.bottom() && x >= h.clip.x).and_then(|h| h.lane);
            if let Some(s) = lane.and_then(|l| self.lanes.get_mut(&l)) { s.to = (s.to - by).clamp(0.0, s.max) }
        } else { self.scroll.to = (self.scroll.to - by).clamp(0.0, self.scroll.max) }
    }

    /// A character from the keyboard: typing anywhere but on the weather page starts a search.
    pub fn typed(&mut self, ch: char) {
        if self.power { return }
        if self.page == Page::Weather {
            let t = &mut self.weather.typed;
            if ch == '\u{8}' { t.pop(); } else if !ch.is_control() && t.chars().count() < 60 { t.push(ch) }
            return
        }
        if ch == '\u{8}' { self.query.pop(); return }
        if ch.is_control() || (ch == ' ' && self.page != Page::Search) || self.query.chars().count() >= 80 { return }
        if self.page != Page::Search { self.query.clear(); self.go(Page::Search) }
        self.query.push(ch);
        self.scroll.to = 0.0;
    }

    pub(super) fn go(&mut self, p: Page) {
        if p == self.page { self.scroll.to = 0.0; return }
        let from = std::mem::replace(&mut self.page, p);
        if self.before.len() > 20 { self.before.remove(0); }
        self.before.push(from);
        self.arrive();
    }

    fn arrive(&mut self) {
        self.scroll = Scroll::default();
        self.enter = 0.0;
        self.busy.set(true);
        self.view.hover = None;
        // the sidebar keeps the focus while one looks through the pages; anything else is gone with its page
        if self.view.focus.as_ref().is_some_and(|f| f.0 > 2) { self.view.focus = None }
    }

    pub fn back(&mut self) -> bool {
        let Some(p) = self.before.pop() else { return false };
        self.page = p;
        self.arrive();
        true
    }

    pub fn button_pressed(&mut self, b: Button, guide: bool) -> Vec<Effect> {
        let was = std::mem::replace(&mut self.pad, true);
        let focus = if guide { &self.guide.focus } else { &self.view.focus };
        let slider = match focus { Some((_, Act::Sound(SoundAct::Level { mic }))) if was => Some(*mic), _ => None };
        let game = focus.as_ref().and_then(|(_, a)| match a { Act::Go(Page::Game(id)) | Act::Play(id) => Some(id.clone()), _ => None });
        match b {
            Button::Go(d @ (Dir::Left | Dir::Right)) if let Some(mic) = slider => self.turn(mic, if d == Dir::Left { -5 } else { 5 }),
            // the first press only shows where the focus is
            Button::Go(_) if !was && self.visible_focus(guide) => vec![],
            Button::Go(d) => { self.step(d, guide); vec![] }
            Button::A => if self.visible_focus(guide) { let a = if guide { self.guide.focus.clone() } else { self.view.focus.clone() }; { let (sec, act) = a.unwrap(); if sec == super::taskbar::SEC_BAR && matches!(act, Act::Go(_) | Act::Search) { self.view.focus = None } self.act(act) } } else { self.step(Dir::Right, guide); vec![] },
            Button::B if guide => vec![Effect::CloseGuide],
            Button::B if self.power => { self.close_power(); vec![] }
            Button::B if self.in_bar() => { self.leave_bar(); vec![] }
            Button::B => { if !self.back() && self.page != Page::Discover { self.go(Page::Discover) } vec![] }
            _ if guide => vec![],
            _ if self.power => vec![],
            Button::X => game.map_or(vec![], |id| self.act(Act::Favorite(id))),
            Button::Y => self.act(Act::Search),
            Button::Menu => game.map_or(vec![], |id| self.act(Act::Play(id))),
            Button::View => { self.jump_to_bar(); vec![] }
            Button::Prev | Button::Next => {
                let tabs = [Page::Discover, Page::Library, Page::Apps];
                let at = tabs.iter().position(|p| *p == self.page).unwrap_or(0);
                self.go(tabs[(at + if b == Button::Next { 1 } else { tabs.len() - 1 }) % tabs.len()].clone());
                vec![]
            }
        }
    }

    fn visible_focus(&self, guide: bool) -> bool {
        let v = if guide { &self.guide } else { &self.view };
        v.focus.as_ref().is_some_and(|f| v.hits.iter().any(|h| (h.sec, &h.act) == (f.0, &f.1)))
    }

    /// Moves the focus and brings its new place into view.
    fn step(&mut self, d: Dir, guide: bool) {
        let v = if guide { &self.guide } else { &self.view };
        let here = v.focus.as_ref().and_then(|f| v.hits.iter().position(|h| (h.sec, &h.act) == (f.0, &f.1)));
        let to = match here {
            // nothing yet, or its page is gone: the first thing worth pressing (Play), else the first of all
            None => v.hits.iter().position(|h| h.sec == 11 || h.sec == 30 || h.sec == 31).or_else(|| v.hits.iter().position(|h| h.page && h.sec > 10)).or_else(|| (!v.hits.is_empty()).then_some(0)),
            Some(i) => {
                // off the screen only counts inside the row or page that can scroll there
                let from = &v.hits[i];
                let near: Vec<usize> = (0..v.hits.len()).filter(|&j| j != i && {
                    let h = &v.hits[j];
                    let shown = h.r.cut(h.clip);
                    (shown.w > 8.0 && shown.h > 8.0) || (h.page && from.page && (h.lane.is_none() || h.lane == from.lane))
                }).collect();
                let nearest = |near: &[usize]| nav::next(from.r, d, &near.iter().map(|&j| v.hits[j].r).collect::<Vec<_>>()).map(|k| near[k]);
                // up and down stay in the sidebar, also across its tiles that cannot be pressed
                let side: Vec<usize> = if from.sec == super::chrome::SEC && !guide && matches!(d, Dir::Up | Dir::Down) { near.iter().copied().filter(|&j| v.hits[j].sec == from.sec).collect() } else { vec![] };
                nearest(&side).or_else(|| nearest(&near))
            }
        };
        let Some(h) = to.map(|i| v.hits[i].clone()) else {
            // nothing further down but the hidden taskbar
            if d == Dir::Down && !guide && !self.power && self.s.hide_bar && !self.in_bar() { self.jump_to_bar() }
            return
        };
        if guide { self.guide.focus = Some((h.sec, h.act)); return }
        self.view.focus = Some((h.sec, h.act));
        if let Some(s) = h.lane.and_then(|l| self.lanes.get_mut(&l)) {
            let x = h.r.x + s.at; // where it is with the row at its start
            let (left, right) = (SIDEBAR + 60.0, self.width - 60.0);
            if x - s.to < left { s.to = (x - left).clamp(0.0, s.max) } else if x + h.r.w - s.to > right { s.to = (x + h.r.w - right).clamp(0.0, s.max) }
        }
        if h.page {
            let y = h.r.y + self.scroll.at;
            let (top, bottom) = (90.0, self.height - BAR - 30.0);
            if y - self.scroll.to < top { self.scroll.to = (y - top).clamp(0.0, self.scroll.max) } else if y + h.r.h - self.scroll.to > bottom { self.scroll.to = (y + h.r.h - bottom).min(y - top).clamp(0.0, self.scroll.max) }
        }
    }

    pub fn act(&mut self, a: Act) -> Vec<Effect> {
        self.busy.set(true);
        self.close_power();
        if !matches!(a, Act::Update(_)) { self.updates.calm() }
        let launch = |g: &Game| Effect::Launch { id: g.installed.then(|| g.id.clone()), name: g.name.clone(), what: g.launch.clone() };
        match a {
            Act::Go(p) => { let guide = self.guide_open; self.go(p); if guide { vec![Effect::Gaming] } else { vec![] } }
            Act::Drawer => { self.drawer(); vec![] }
            Act::Back => { if !self.back() { self.go(Page::Library) } vec![] }
            Act::Play(id) => self.game(&id).map(launch).into_iter().collect(),
            Act::Favorite(id) => { self.s.toggle_favorite(&id); vec![Effect::Save] }
            Act::Folder(id) => self.game(&id).and_then(|g| g.dir.clone()).map(Effect::Folder).into_iter().collect(),
            Act::Manage(id) => self.game(&id).and_then(|g| Some(Effect::Launch { id: None, name: g.platform.name().into(), what: g.manage.clone()? })).into_iter().collect(),
            Act::Remove(id) => {
                self.s.manual.retain(|m| !(m.game && crate::library::manual_id(&m.path) == id));
                self.s.favorites.retain(|f| *f != id);
                self.games.retain(|g| g.id != id);
                self.back();
                vec![Effect::Save]
            }
            Act::RunApp(row) => {
                let name = self.apps.iter().find(|x| x.row == row).map_or(row.clone(), |x| x.name.clone());
                let what = row.strip_prefix(winrust_common::apps::ROW_PREFIX).map_or_else(|| Launch::Open(row.clone()), |id| match winrust_common::apps::program_path(id) {
                    Some(p) => Launch::Open(p), // a desktop program: the activation manager starts only packaged ones
                    None => Launch::App(id.into()),
                });
                vec![Effect::Launch { id: None, name, what }]
            }
            Act::RemoveApp(row) => { self.s.manual.retain(|m| m.game || m.path != row); self.apps.retain(|x| !(x.manual && x.row == row)); vec![Effect::Save] }
            Act::Add { game } => vec![Effect::Pick { game }],
            Act::Scan => if self.scanning { vec![] } else { vec![Effect::Scan] },
            Act::Desktop => vec![Effect::Desktop],
            Act::Search => { self.go(Page::Search); vec![] }
            Act::ClearSearch => { self.query.clear(); vec![] }
            Act::Key(k) => { self.typed(k); vec![] }
            Act::Platform(p) => { (self.platform, self.favorites) = (p, false); vec![] }
            Act::Favorites => { (self.platform, self.favorites) = (None, true); vec![] }
            Act::Installed => { self.s.installed_only ^= true; vec![Effect::Save] }
            Act::Sort => { self.s.sort = (self.s.sort + 1) % SORTS.len(); vec![Effect::Save] }
            Act::Set(i) => self.set(i),
            Act::Window(h) => vec![Effect::Window(h)],
            Act::Slide(lane, right) => { let page = self.width - SIDEBAR - 200.0; if let Some(s) = self.lanes.get_mut(&lane) { s.to = (s.to + if right { page } else { -page }).clamp(0.0, s.max) } vec![] }
            Act::Hero(i) => { self.hero = i; vec![] }
            Act::Volume(by) => self.turn(false, by),
            Act::Power(a) => self.power_act(a),
            Act::Sound(a) => self.sound_act(a),
            Act::SoundSettings => vec![Effect::Launch { id: None, name: "Windows Settings".into(), what: Launch::Open("ms-settings:sound".into()) }],
            Act::Network => vec![Effect::Launch { id: None, name: "Windows Settings".into(), what: Launch::Open("ms-settings:network".into()) }],
            Act::Pin(row) => self.pins.iter().find(|p| p.row == row).map(|p| Effect::Launch { id: None, name: p.name.clone(), what: p.what.clone() }).into_iter().collect(),
            Act::Gaming => vec![Effect::Gaming],
            Act::CloseGuide => vec![Effect::CloseGuide],
            Act::Update(a) => self.updates_act(a),
            Act::Offer(id) => self.offer(&id).map(|o| Effect::Launch { id: None, name: o.platform.name().into(), what: o.open.clone() }).into_iter().collect(),
            Act::Boost => self.boost_switch(),
            Act::ChooseBoost => self.choose_boost(),
            Act::StartBoost => self.boost.press(),
            Act::PickApp(name) => self.pick_app(name),
            Act::PickService(i) => self.pick_service(i),
            Act::Speed => self.speed.press(),
            Act::PickPlace(i) => self.pick_place(i),
            Act::ForgetPlace => self.forget_place(),
            Act::Degrees => { self.s.fahrenheit ^= true; vec![Effect::Save] }
            Act::WeatherCredit => weather_page::credit(),
            Act::GameBar => vec![Effect::Launch { id: None, name: "Windows Settings".into(), what: Launch::Open("ms-settings:gaming-gamebar".into()) }],
        }
    }


    fn set(&mut self, i: usize) -> Vec<Effect> {
        match i {
            0 => { let at = SCALES.iter().position(|s| (s - self.s.scale).abs() < 0.01).unwrap_or(2); self.s.scale = SCALES[(at + 1) % SCALES.len()] }
            1 => self.s.hide_bar ^= true,
            2 => self.s.animations ^= true,
            3 => { self.s.download_art ^= true; self.loader.online.store(self.s.download_art, std::sync::atomic::Ordering::Relaxed); self.drop_pictures() }
            4 => { self.s.guide_button ^= true; return vec![Effect::Save, Effect::HomeButton] }
            5 => { self.s.hotkey = (self.s.hotkey + 1) % HOTKEYS.len(); return vec![Effect::Save, Effect::Hotkey] }
            6 => self.s.guide_over_games ^= true,
            11 => self.s.rest_desktop ^= true,
            8 => return vec![Effect::Replace(!self.replaces)],
            _ => {}
        }
        vec![Effect::Save]
    }
}
