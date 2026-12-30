//! The guide the Home button opens: a window of its own at the left edge, over the game, the gaming desktop or the normal one.
//! It draws nothing into other programs and does not need the taskbar.
use super::{popup::{Ending, POWER}, *};

pub const GUIDE_W: f32 = 470.0;
pub const GUIDE_H: f32 = 876.0;
const SEC: u32 = 50;
/// The running apps: the game is one of them and also what "Return to" leads to, so they need a section of their own.
const SEC_APPS: u32 = 51;
const K: f32 = 26.0;

/// What the guide shows: itself, the power menu, or the question before ending the session.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View_ { #[default] Main, Power, Sure(Ending) }

pub fn guide_size(k: f32) -> (u32, u32) { ((GUIDE_W * k).round() as u32, (GUIDE_H * k).round() as u32) }

impl Ui {
    /// Always opens on its first view, with nothing chosen yet.
    pub fn open_guide(&mut self) { (self.guide, self.guide_view) = Default::default() }

    /// Another view, with the focus on its first and harmless entry.
    pub(super) fn guide_at(&mut self, v: View_, first: Act) { self.guide_view = v; self.guide.focus = Some((SEC, first)); self.guide.hover = None }

    /// B: one view back. False = it was the first, so the guide closes.
    pub(super) fn guide_back(&mut self) -> bool {
        match self.guide_view {
            View_::Main => return false,
            View_::Power => self.guide_at(View_::Main, Act::Power(PowerAct::Menu)),
            View_::Sure(_) => self.guide_at(View_::Power, Act::Power(PowerAct::Lock)),
        }
        true
    }

    /// The open window of an installed game: its program lies in the game's folder.
    pub fn playing(&self) -> Option<(isize, String)> {
        self.windows.iter().find_map(|w| {
            let exe = w.exe.to_lowercase();
            let g = self.games.iter().filter(|g| g.installed).find(|g| g.dir.as_ref().is_some_and(|d| { let d = d.to_string_lossy().to_lowercase(); d.len() > 3 && exe.strip_prefix(d.trim_end_matches('\\')).is_some_and(|rest| rest.starts_with('\\')) }))?;
            Some((w.hwnd, g.name.clone()))
        })
    }

    pub fn draw_guide(&mut self, c: &Canvas) {
        self.begin(c, true);
        self.clip = R::new(0.0, 0.0, GUIDE_W, GUIDE_H);
        let all = self.clip.grow(-1.0);
        c.fade(all, K, &[(0.0, look::tint().a(0.96)), (0.35, bg().a(0.97)), (1.0, bg().a(0.97))], false);
        c.fade(all, K, &[(0.0, WHITE.a(0.10)), (0.12, WHITE.a(0.02)), (1.0, WHITE.a(0.03))], false);
        c.line(all, K, WHITE.a(0.22), 1.3);
        let (x, w) = (22.0, GUIDE_W - 44.0);
        c.text(&self.clock.0, R::new(x + 6.0, 18.0, 200.0, 40.0), bold(30), TEXT, Align::Left);
        c.text(&self.clock.1, R::new(x + 6.0, 56.0, 200.0, 20.0), regular(15), DIM, Align::Left);
        c.icon('\u{e7fc}', R::new(GUIDE_W - 62.0, 22.0, 34.0, 30.0), 26, if self.controller { accent() } else { WHITE.a(0.3) });
        let pad = if self.controller { self.battery_text().replace("Connected. It does not report its battery.", "Connected") } else { "No controller".into() };
        c.text(&pad, R::new(GUIDE_W - 250.0, 54.0, 222.0, 22.0), regular(14), DIM, Align::Right);
        match self.guide_view { View_::Main => self.guide_main(c, x, w), View_::Power => self.guide_power(c, x, w), View_::Sure(e) => self.guide_sure(c, x, w, e) }
        self.end();
    }

    /// The focus stays inside its row: they are close together here.
    fn edge(&self, c: &Canvas, r: R, l: &Look) { if l.focus { c.fill(r, 13.0, accent().a(0.12)); c.line(r.grow(-1.0), 12.0, accent().a(0.35 + 0.65 * l.hot), 3.0) } }

    fn small(&self, c: &Canvas, x: f32, y: f32, t: &str) { c.text(t, R::new(x + 6.0, y, 300.0, 22.0), semibold(14), FAINT, Align::Left) }

    fn guide_main(&mut self, c: &Canvas, x: f32, w: f32) {
        let playing = self.playing();
        let (act, name) = match &playing { Some((h, n)) => (Act::Window(*h), format!("Return to {n}")), None => (Act::CloseGuide, "Return".to_string()) };
        self.item(c, R::new(x, 90.0, w, 52.0), act, if playing.is_some() { '\u{e768}' } else { '\u{e72b}' }, &name);
        self.item(c, R::new(x, 146.0, w, 52.0), Act::Gaming, '\u{e80f}', "Gaming Desktop");

        self.small(c, x, 208.0, "Running apps");
        let wins: Vec<system::Win> = self.windows.iter().take(7).cloned().collect();
        if wins.is_empty() { c.text("No other windows are open", R::new(x + 6.0, 238.0, w, 40.0), regular(15), DIM, Align::Left) }
        let mut tip = None;
        for (i, win) in wins.iter().enumerate() {
            let r = R::new(x + i as f32 * 61.0, 234.0, 54.0, 54.0);
            let l = self.hit(r, SEC_APPS, Act::Window(win.hwnd));
            c.fill(r, 13.0, WHITE.a(0.06 + 0.12 * l.hot));
            let slot = r.grow(-10.0);
            let art = Art { icon: Some(win.exe.clone()), ..Default::default() };
            if let Some((b, _, a)) = self.bitmap(c, &win.exe, &art, slot) { c.image(&b, slot, 0.0, a, 1.0, 0.5) } else { c.icon('\u{ecaa}', slot, 22, FAINT) }
            if l.hot > 0.5 { tip = Some(win.title.clone()) }
            self.edge(c, r, &l);
        }
        if let Some(t) = tip { c.text(&t, R::new(x + 120.0, 208.0, w - 126.0, 22.0), regular(14), TEXT, Align::Right) }

        self.small(c, x, 300.0, "Play again");
        let games: Vec<Game> = self.games.iter().filter(|g| g.installed).take(4).cloned().collect();
        if games.is_empty() { c.text("No installed games found yet", R::new(x + 6.0, 330.0, w, 40.0), regular(15), DIM, Align::Left) }
        let mut tip = None;
        for (i, g) in games.iter().enumerate() {
            let r = R::new(x + i as f32 * 107.0, 326.0, 100.0, 78.0);
            let l = self.hit(r, SEC, Act::Play(g.id.clone()));
            c.fill(r, 12.0, raised());
            self.picture(c, &format!("{}#guide", g.id), &g.cover, r, 12.0, 1.0, 0.3);
            c.line(r, 12.0, WHITE.a(0.14 + 0.4 * l.hot), 1.0);
            if l.hot > 0.5 { tip = Some(g.name.clone()) }
            self.edge(c, r, &l);
        }
        if let Some(t) = tip { c.text(&t, R::new(x + 120.0, 300.0, w - 126.0, 22.0), regular(14), TEXT, Align::Right) }

        let b = R::new(x, 418.0, w, 58.0);
        let l = self.hit(b, SEC, Act::Boost);
        c.fill(b, 13.0, WHITE.a(0.06 + 0.09 * l.hot));
        c.icon('\u{e945}', R::new(b.x + 16.0, b.y, 26.0, b.h), 22, if self.boost.on() { accent() } else { TEXT });
        c.text("Gaming Mode", R::new(b.x + 58.0, b.y + 8.0, 220.0, 22.0), semibold(16), TEXT, Align::Left);
        c.text(&if self.boost.quiet() { "Starts with your last choice".to_string() } else { self.boost.text() }, R::new(b.x + 58.0, b.y + 30.0, b.w - 150.0, 20.0), regular(13), DIM, Align::Left);
        self.toggle(c, R::new(b.right() - 70.0, b.y + 14.0, 54.0, 30.0), self.boost.on());
        self.edge(c, b, &l);

        let now = self.perf.now();
        let b = R::new(x, 484.0, w, 58.0);
        let l = self.hit(b, SEC, Act::Go(Page::Perf));
        c.fill(b, 13.0, WHITE.a(0.06 + 0.09 * l.hot));
        for (i, (name, v)) in [("CPU", now.cpu), ("GPU", now.gpu), ("RAM", now.ram), ("VRAM", now.vram)].into_iter().enumerate() {
            let cell = R::new(b.x + i as f32 * b.w / 4.0, b.y, b.w / 4.0, b.h);
            c.text(name, R::new(cell.x, b.y + 8.0, cell.w, 18.0), regular(13), DIM, Align::Center);
            c.text(&stats::percent(v), R::new(cell.x, b.y + 27.0, cell.w, 24.0), semibold(18), TEXT, Align::Center);
        }
        self.edge(c, b, &l);

        self.small(c, x, 554.0, "Volume");
        for (dx, by, icon) in [(0.0, -5, '\u{e949}'), (w - 50.0, 5, '\u{e948}')] { self.button(c, R::new(x + dx, 580.0, 50.0, 44.0), SEC, Act::Volume(by), Some(icon), "", false) }
        let line = R::new(x + 68.0, 598.0, w - 186.0, 8.0);
        let (level, muted) = (self.side(false).level, self.side(false).muted);
        c.fill(line, 4.0, WHITE.a(0.12));
        if let Some(v) = level { c.fill(R { w: (line.w * v as f32 / 100.0).max(0.1), ..line }, 4.0, if muted { FAINT } else { accent() }) }
        c.text(&level.map_or("—".into(), |v| format!("{v}%")), R::new(line.right() + 4.0, 580.0, 48.0, 44.0), semibold(15), TEXT, Align::Right);

        // one press takes the next device, so nothing has to be opened over a game
        let devices = &self.side(false).devices;
        let at = devices.iter().position(|d| d.default);
        let name = at.map_or("No sound device".to_string(), |i| devices[i].name.clone());
        let next = at.filter(|_| devices.len() > 1).map(|i| devices[(i + 1) % devices.len()].id.clone());
        let b = R::new(x, 632.0, w, 46.0);
        let ink = if next.is_some() { TEXT } else { DIM };
        let l = self.hit(b, SEC, next.map_or(Act::Go(Page::Audio), |id| Act::Sound(SoundAct::Device(id))));
        c.fill(b, 13.0, WHITE.a(0.06 + 0.09 * l.hot));
        c.icon('\u{e7f5}', R::new(b.x + 16.0, b.y, 26.0, b.h), 20, ink);
        c.text(&name, R::new(b.x + 58.0, b.y, b.w - 130.0, b.h), semibold(15), ink, Align::Left);
        c.text(if ink == TEXT { "Next" } else { "Audio" }, R::new(b.x, b.y, b.w - 18.0, b.h), regular(14), DIM, Align::Right);
        self.edge(c, b, &l);

        self.item(c, R::new(x, 692.0, w, 50.0), Act::Desktop, '\u{e8fc}', "Windows desktop");
        self.item(c, R::new(x, 746.0, w, 50.0), Act::Go(Page::Settings), '\u{e713}', "Settings");
        self.item(c, R::new(x, 800.0, w, 50.0), Act::Power(PowerAct::Menu), '\u{e7e8}', "Power");
    }

    fn guide_power(&mut self, c: &Canvas, x: f32, w: f32) {
        c.text("Power", R::new(x + 6.0, 100.0, w, 36.0), bold(24), TEXT, Align::Left);
        for (i, (a, icon, name)) in POWER.into_iter().enumerate() { self.item(c, R::new(x, 150.0 + i as f32 * 66.0, w, 58.0), Act::Power(a), icon, name) }
        self.item(c, R::new(x, 500.0, w, 58.0), Act::Shut, '\u{e72b}', "Back");
    }

    fn guide_sure(&mut self, c: &Canvas, x: f32, w: f32, e: Ending) {
        c.text(e.words().0, R::new(x + 6.0, 100.0, w, 36.0), bold(24), TEXT, Align::Left);
        c.text("Programs with unsaved work can lose it.", R::new(x + 6.0, 138.0, w, 26.0), regular(16), DIM, Align::Left);
        self.item(c, R::new(x, 184.0, w, 58.0), Act::Shut, '\u{e711}', "Cancel");
        self.item(c, R::new(x, 250.0, w, 58.0), Act::Power(PowerAct::Sure(e)), '\u{e73e}', e.words().1);
    }

    fn item(&mut self, c: &Canvas, r: R, act: Act, icon: char, name: &str) {
        let l = self.hit(r, SEC, act);
        c.fill(r, 13.0, WHITE.a(0.06 + 0.09 * l.hot));
        c.icon(icon, R::new(r.x + 16.0, r.y, 26.0, r.h), 20, TEXT);
        c.text(name, R::new(r.x + 58.0, r.y, r.w - 68.0, r.h), semibold(16), TEXT, Align::Left);
        self.edge(c, r, &l);
    }
}
