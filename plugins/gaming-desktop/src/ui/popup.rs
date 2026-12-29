//! Small panels over the page: options, notifications, controller, the person, and the power menu with its question. While one
//! is open nothing below can be reached; closing it gives the focus back to where it was.
use super::*;
use crate::pad::Battery;

pub(super) const SEC: u32 = 60;
const ROW: f32 = 54.0;
const TILE: f32 = 168.0;
const GAP: f32 = 16.0;
const INSET: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PowerAct { Menu, Lock, Sleep, Restart, Off, SignOut, /// The answer to "are you sure?".
    Sure(Ending) }
/// What ends the session, and so asks first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ending { Restart, Off, SignOut }
impl Ending {
    pub(super) fn words(self) -> (&'static str, &'static str) {
        match self { Ending::Restart => ("Restart this PC?", "Restart"), Ending::Off => ("Shut down this PC?", "Shut down"), Ending::SignOut => ("Sign out of Windows?", "Sign out") }
    }
    fn effect(self) -> Effect { match self { Ending::Restart => Effect::Restart, Ending::Off => Effect::TurnOff, Ending::SignOut => Effect::SignOut } }
}
pub(super) const POWER: [(PowerAct, char, &str); 5] = [(PowerAct::Lock, '\u{e72e}', "Lock"), (PowerAct::Sleep, '\u{e708}', "Sleep"), (PowerAct::Restart, '\u{e777}', "Restart"), (PowerAct::Off, '\u{e7e8}', "Shut down"), (PowerAct::SignOut, '\u{f3b1}', "Sign out")];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Popup { Power, Sure(Ending), Game(String), More, Bell, Pad, Me }

struct Item { act: Act, icon: char, name: String }
fn item(act: Act, icon: char, name: impl Into<String>) -> Item { Item { act, icon, name: name.into() } }

impl Ui {
    pub(super) fn power_act(&mut self, a: PowerAct) -> Vec<Effect> {
        let ask = match a {
            PowerAct::Menu => { if self.guide_open { self.guide_at(guide::View_::Power, Act::Power(PowerAct::Lock)) } else { self.open_popup(Popup::Power) } return vec![] }
            PowerAct::Lock => return vec![Effect::Lock],
            PowerAct::Sleep => return vec![Effect::Sleep],
            PowerAct::Sure(e) => return vec![e.effect()],
            PowerAct::Restart => Ending::Restart,
            PowerAct::Off => Ending::Off,
            PowerAct::SignOut => Ending::SignOut,
        };
        if self.guide_open { self.guide_at(guide::View_::Sure(ask), Act::Shut) } else { self.open_popup(Popup::Sure(ask)) }
        vec![]
    }

    pub(super) fn open_popup(&mut self, p: Popup) {
        self.close_popup();
        // the harmless answer first: pressing A twice ends nothing
        let first = match &p { Popup::Power => Some(Act::Power(PowerAct::Lock)), Popup::Sure(_) => Some(Act::Shut), Popup::Bell if self.log.is_empty() => Some(Act::Shut), _ => None };
        if p == Popup::Bell { self.unread = false }
        let first = first.or_else(|| self.items(&p).into_iter().next().map(|i| i.act)).unwrap_or(Act::Shut);
        self.under = self.view.focus.replace((SEC, first));
        self.view.hover = None;
        self.popup = Some(p);
        self.risen = 0.0;
        self.busy.set(true);
    }

    /// The focus is back where it was. False = none was open.
    pub fn close_popup(&mut self) -> bool {
        if self.popup.take().is_none() { return false }
        self.view.focus = self.under.take();
        self.view.hover = None;
        true
    }

    /// Menu on the controller, the menu key, a right click: for the game that is chosen, else for the program.
    pub(super) fn options(&mut self) -> Vec<Effect> {
        let on = if self.pad { &self.view.focus } else { &self.view.hover };
        let game = on.as_ref().and_then(|(_, a)| match a { Act::Go(Page::Game(id)) | Act::Play(id) | Act::Favorite(id) => Some(id.clone()), _ => None });
        let game = game.or_else(|| match &self.page { Page::Game(id) => Some(id.clone()), _ => None });
        self.open_popup(match game { Some(id) if self.game(&id).is_some() => Popup::Game(id), _ => Popup::More });
        vec![]
    }

    fn items(&self, p: &Popup) -> Vec<Item> {
        match p {
            Popup::Game(id) => {
                let Some(g) = self.game(id) else { return vec![] };
                let mut v = vec![if g.installed { item(Act::Play(id.clone()), '\u{e768}', "Play") } else { item(Act::Play(id.clone()), '\u{e896}', "Install") }];
                v.push(if self.s.is_favorite(id) { item(Act::Favorite(id.clone()), '\u{e735}', "Remove from favorites") } else { item(Act::Favorite(id.clone()), '\u{e734}', "Add to favorites") });
                if self.page != Page::Game(id.clone()) { v.push(item(Act::Go(Page::Game(id.clone())), '\u{e946}', "Details")) }
                if g.dir.as_ref().is_some_and(|d| d.is_dir()) { v.push(item(Act::Folder(id.clone()), '\u{e838}', "Open folder")) }
                if g.manage.is_some() { v.push(item(Act::Manage(id.clone()), '\u{e8a7}', format!("Show in {}", g.platform.name()))) }
                if g.platform == Platform::Manual { v.push(item(Act::Remove(id.clone()), '\u{e74d}', "Remove from library")) }
                v
            }
            Popup::More => vec![
                item(Act::Scan, '\u{e895}', if self.scanning { "Scanning…" } else { "Scan PC games" }), item(Act::Add { game: true }, '\u{e710}', "Add a game"),
                item(Act::Go(Page::Look), '\u{e790}', "Customize"), item(Act::Desktop, '\u{e8fc}', "Switch to desktop"), item(Act::Power(PowerAct::Menu), '\u{e7e8}', "Power"),
            ],
            Popup::Me => vec![
                item(Act::Boost, '\u{e945}', if self.boost.on() { "Turn off Gaming Mode" } else { "Gaming Mode" }), item(Act::Go(Page::Perf), '\u{e9d9}', "Performance"),
                item(Act::Go(Page::Look), '\u{e790}', "Customize"), item(Act::Go(Page::Platforms), '\u{e81e}', "Game Platforms"),
                item(Act::Desktop, '\u{e8fc}', "Switch to desktop"), item(Act::Update(UpdateAct::Start), '\u{e777}', self.updates.label()), item(Act::Go(Page::Audio), '\u{e995}', "Audio"),
                item(Act::Go(Page::Settings), '\u{e713}', "Settings"), item(Act::Power(PowerAct::Lock), '\u{e72e}', "Lock"), item(Act::Power(PowerAct::Menu), '\u{e7e8}', "Power"),
            ],
            Popup::Bell => if self.log.is_empty() { vec![] } else { vec![item(Act::ClearLog, '\u{e74d}', "Clear all")] },
            Popup::Pad => vec![item(Act::Bluetooth, '\u{e702}', "Bluetooth and devices"), item(Act::Go(Page::Settings), '\u{e713}', "Controller settings")],
            Popup::Power | Popup::Sure(_) => vec![],
        }
    }

    pub fn battery_text(&self) -> String {
        if !self.controller { return "No controller connected".into() }
        match self.battery {
            Some(Battery::Wired) => "Connected by cable".into(),
            Some(Battery::Level(n)) => format!("Battery {}", ["empty", "low", "medium", "full"][n.min(3) as usize]),
            None => "Connected. It does not report its battery.".into(),
        }
    }

    /// Heading, lines of text, and how wide.
    fn about(&self, p: &Popup) -> (String, Vec<(String, String)>, f32) {
        match p {
            Popup::Game(id) => (self.game(id).map_or(String::new(), |g| g.name.clone()), vec![], 420.0),
            Popup::More => ("Options".into(), vec![], 380.0),
            Popup::Me => (self.user.0.clone(), vec![], 380.0),
            Popup::Pad => ("Controller".into(), vec![(self.battery_text(), String::new())], 420.0),
            Popup::Bell => ("Notifications".into(), if self.log.is_empty() { vec![("Nothing new".into(), String::new())] } else { self.log.iter().rev().take(6).cloned().collect() }, 500.0),
            Popup::Sure(e) => (e.words().0.into(), vec![("Programs with unsaved work can lose it. Save first.".into(), String::new())], 520.0),
            Popup::Power => ("Power".into(), vec![], POWER.len() as f32 * (TILE + GAP) - GAP + 2.0 * INSET),
        }
    }

    /// How tall an entry is: less where the long menu of the person would leave the screen.
    fn row(&self, p: &Popup) -> f32 { ((self.height - 104.0 - 78.0 - 18.0 - 12.0) / self.items(p).len().max(1) as f32).min(ROW) }

    pub(super) fn popup_area(&self, p: &Popup) -> R {
        let (_, lines, w) = self.about(p);
        let rows = self.items(p).len() as f32;
        let h = 78.0 + lines.len() as f32 * if *p == Popup::Bell { 50.0 } else { 36.0 } + match p { Popup::Power => 190.0 + INSET, Popup::Sure(_) => 56.0 + INSET + 14.0, _ => rows * self.row(p) + 18.0 };
        match p {
            Popup::Bell | Popup::Pad | Popup::Me => R::new(self.width - 32.0 - w, 104.0, w, h),
            _ => R::new((self.width - w) / 2.0, (self.height - h) / 2.0, w, h),
        }
    }

    pub(super) fn beside_popup(&self, x: f32, y: f32) -> bool { self.popup.as_ref().is_some_and(|p| !self.popup_area(p).has(x, y)) }

    pub(super) fn popup(&mut self, c: &Canvas) {
        let Some(p) = self.popup.clone() else { return };
        self.risen = self.toward(self.risen, 1.0, 18.0, 0.01);
        self.view.hits.clear();
        let all = R::new(0.0, 0.0, self.width, self.height);
        (self.lane, self.paged, self.clip) = (None, false, all);
        let corner = matches!(p, Popup::Bell | Popup::Pad | Popup::Me);
        c.fill(all, 0.0, rgb(0).a(if corner { 0.28 } else { 0.56 } * self.risen));
        let area = R { y: self.popup_area(&p).y + 14.0 * (1.0 - self.risen), ..self.popup_area(&p) };
        c.open_faded(area.grow(20.0), self.risen);
        self.glass_a(c, area, 24.0, 0.80);
        let (title, lines, _) = self.about(&p);
        let (x, w) = (area.x + INSET, area.w - 2.0 * INSET);
        c.text(&title, R::new(x, area.y + 20.0, w, 38.0), bold(24), TEXT, Align::Left);
        let mut y = area.y + 70.0;
        for (text, when) in &lines {
            let tall = if p == Popup::Bell { 50.0 } else { 36.0 };
            let time = c.g.text_width(when, regular(14)) + 8.0;
            c.text(text, R::new(x, y, w - time, tall), regular(17), TEXT.a(0.86), Align::Left);
            c.text(when, R::new(x, y, w, tall), regular(14), DIM, Align::Right);
            y += tall;
        }
        match &p {
            Popup::Power => for (i, (a, icon, name)) in POWER.into_iter().enumerate() {
                let r = R::new(x + i as f32 * (TILE + GAP), y + 4.0, TILE, 180.0);
                let l = self.hit(r, SEC, Act::Power(a));
                c.fill(r, 16.0, WHITE.a(0.07 + 0.12 * l.hot));
                c.line(r, 16.0, EDGE, 1.0);
                c.icon(icon, R::new(r.x, r.y + 34.0, r.w, 64.0), 42, TEXT);
                c.text(name, R::new(r.x, r.y + 118.0, r.w, 30.0), semibold(19), TEXT, Align::Center);
                self.ring(c, r, 16.0, &l);
            },
            Popup::Sure(e) => {
                let half = (w - GAP) / 2.0;
                self.button(c, R::new(x, y + 14.0, half, 56.0), SEC, Act::Shut, None, "Cancel", false);
                self.button(c, R::new(x + half + GAP, y + 14.0, half, 56.0), SEC, Act::Power(PowerAct::Sure(*e)), None, e.words().1, true);
            }
            _ => for i in self.items(&p) {
                let r = R::new(area.x + 14.0, y, area.w - 28.0, self.row(&p) - 4.0);
                let lit = i.act == Act::Boost && self.boost.on();
                let l = self.hit(r, SEC, i.act);
                c.fill(r, 12.0, WHITE.a(0.13 * l.hot));
                c.icon(i.icon, R::new(r.x + 16.0, r.y, 26.0, r.h), 20, if lit { accent() } else { TEXT });
                c.text(&i.name, R::new(r.x + 58.0, r.y, r.w - 66.0, r.h), semibold(18), TEXT, Align::Left);
                self.ring(c, r, 12.0, &l);
                y += self.row(&p);
            },
        }
        c.close_faded();
    }
}
