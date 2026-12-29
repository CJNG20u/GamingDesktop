//! Customize: colours, background and what is on the screen. And the page of the gaming launchers.
use super::{pages::PAD, *};
use crate::look::{ACCENTS, THEMES};

const SEC: u32 = 28;
const LAUNCHERS: u32 = 29;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LookAct { Theme(usize), Accent(usize), Backdrop(usize), Picture }

impl Ui {
    pub(super) fn look_act(&mut self, a: LookAct) -> Vec<Effect> {
        match a {
            LookAct::Theme(i) => self.s.theme = i,
            LookAct::Accent(i) => self.s.accent = i,
            LookAct::Backdrop(1) if self.s.picture.is_none() => return vec![Effect::PickPicture],
            LookAct::Backdrop(i) => self.s.backdrop = i,
            LookAct::Picture => return vec![Effect::PickPicture],
        }
        vec![Effect::Save]
    }

    pub(super) fn look_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Customize");
        let (x, w, mut y) = (r.x + PAD, (r.w - 2.0 * PAD).min(1250.0), y + 96.0);
        let title = |c: &Canvas, y: f32, t: &str| c.text(t, R::new(x + 4.0, y, w, 28.0), semibold(19), TEXT, Align::Left);
        title(c, y, "Theme");
        let tw = ((w - 3.0 * 16.0) / 4.0).min(290.0);
        for (i, (name, low, mid, high)) in THEMES.into_iter().enumerate() {
            let b = R::new(x + i as f32 * (tw + 16.0), y + 38.0, tw, 104.0);
            let l = self.hit(b, SEC, Act::Look(LookAct::Theme(i)));
            c.fade(b, 14.0, &[(0.0, rgb(high)), (0.5, rgb(mid)), (1.0, rgb(low))], true);
            c.line(b, 14.0, WHITE.a(0.14 + 0.2 * l.hot), 1.0);
            c.text(name, R::new(b.x + 18.0, b.bottom() - 44.0, b.w - 60.0, 32.0), semibold(17), TEXT, Align::Left);
            self.mark(c, b, i == self.s.theme);
            self.ring(c, b, 14.0, &l);
        }
        y += 166.0;
        title(c, y, "Accent color");
        for (i, (name, color)) in ACCENTS.into_iter().enumerate() {
            let b = R::new(x + i as f32 * 142.0, y + 38.0, 128.0, 56.0);
            let l = self.hit(b, SEC, Act::Look(LookAct::Accent(i)));
            c.fill(b, 14.0, panel().to(raised(), l.hot));
            c.line(b, 14.0, if i == self.s.accent { rgb(color) } else { EDGE }, if i == self.s.accent { 2.0 } else { 1.0 });
            c.dot(b.x + 28.0, b.y + 28.0, 11.0, rgb(color));
            c.text(name, R::new(b.x + 50.0, b.y, 76.0, b.h), semibold(16), TEXT, Align::Left);
            self.ring(c, b, 14.0, &l);
        }
        y += 118.0;
        title(c, y, "Background");
        let mut at = x;
        for (i, name) in BACKDROPS.into_iter().enumerate() { at = self.chip_in(c, at, y + 38.0, SEC, Act::Look(LookAct::Backdrop(i)), name, self.s.backdrop == i) }
        if self.s.picture.is_some() { self.chip_in(c, at, y + 38.0, SEC, Act::Look(LookAct::Picture), "Choose another picture", false); }
        y += 100.0;
        title(c, y, "Layout");
        y += 38.0;
        let rows: [(usize, &str, &str, Result<bool, String>); 6] = [
            (0, "Interface size", "On top of the size your screen's resolution gives.", Err(format!("{:.0}%", self.s.scale * 100.0))),
            (1, "Taskbar", "Auto-hide shows it at the bottom edge. Disabled leaves the console alone.", Err(BARS[self.s.bar].into())),
            (12, "Performance panel", "Processor, graphics card and memory at the bottom left, except on Discover.", Ok(self.s.stats)),
            (13, "Button hints", "What the buttons do, at the bottom right, except on Discover.", Ok(self.s.hints)),
            (2, "Animations", "Follows Windows as well: off there is off here.", Ok(self.s.animations)),
            (14, "Reduced effects", "No glass, glow or cross-fades, and smaller backgrounds. For slower PCs.", Ok(self.s.reduced)),
        ];
        for (i, name, about, value) in rows { self.setting(c, R::new(x, y, w, 72.0), SEC, Act::Set(i), name, about, value); y += 80.0 }
        y
    }

    fn mark(&self, c: &Canvas, b: R, on: bool) {
        if !on { return }
        c.line(b, 14.0, accent(), 2.5);
        c.dot(b.right() - 26.0, b.y + 26.0, 12.0, accent());
        c.icon('\u{e73e}', R::new(b.right() - 38.0, b.y + 14.0, 24.0, 24.0), 13, rgb(0x101113));
    }

    pub(super) fn setting(&mut self, c: &Canvas, b: R, sec: u32, act: Act, name: &str, about: &str, value: Result<bool, String>) {
        let l = self.hit(b, sec, act);
        c.fill(b, 14.0, panel().to(raised(), l.hot));
        c.line(b, 14.0, EDGE, 1.0);
        c.text(name, R::new(b.x + 22.0, b.y + b.h / 2.0 - 25.0, b.w - 320.0, 24.0), semibold(17), TEXT, Align::Left);
        c.text(about, R::new(b.x + 22.0, b.y + b.h / 2.0 + 1.0, b.w - 280.0, 22.0), regular(14), DIM, Align::Left);
        match value { Ok(on) => self.switch(c, b.right() - 62.0, b.y + b.h / 2.0 - 10.0, on), Err(t) => c.text(&t, R::new(b.right() - 262.0, b.y, 240.0, b.h), semibold(16), TEXT, Align::Right) }
        self.ring(c, b, 14.0, &l);
    }

    pub(super) fn platforms_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Game Platforms");
        let (x, w, y) = (r.x + PAD, r.w - 2.0 * PAD, y + 96.0);
        let all = self.launchers.clone();
        if all.is_empty() { c.text("No gaming launcher was found on this PC. Install Steam, the Xbox app or another one and scan again.", R::new(x + 4.0, y, w, 30.0), regular(17), DIM, Align::Left); return y + 40.0 }
        let cols = ((w + 18.0) / 420.0).floor().max(1.0);
        let bw = (w - (cols - 1.0) * 18.0) / cols;
        for (i, l) in all.iter().enumerate() {
            let b = R::new(x + (i % cols as usize) as f32 * (bw + 18.0), y + (i / cols as usize) as f32 * 146.0, bw, 128.0);
            let h = self.hit(b, LAUNCHERS, Act::Launcher(i));
            c.fill(b, 18.0, panel().to(raised(), h.hot));
            c.line(b, 18.0, EDGE, 1.0);
            let sign = R::new(b.x + 26.0, b.y + 34.0, 60.0, 60.0);
            // the Xbox app is a package: its icon comes from the Start menu's list
            let icon = l.icon.clone().or_else(|| self.apps.iter().find(|a| a.name == l.name).map(|a| a.row.clone()));
            match icon.and_then(|i| self.bitmap(c, &i, &Art { icon: Some(i.clone()), ..Default::default() }, sign)) { Some((p, _, a)) => c.image(&p, sign, 0.0, a, 1.0, 0.5), None => c.icon('\u{e7fc}', sign, 40, TEXT) }
            let n = self.games.iter().filter(|g| g.installed && Some(g.platform) == l.platform).count();
            c.text(l.name, R::new(b.x + 112.0, b.y + 32.0, b.w - 130.0, 32.0), semibold(22), TEXT, Align::Left);
            let about = match (l.platform, n) { (None, _) => "Open the launcher".into(), (_, 0) => "No games installed".into(), (_, 1) => "1 game installed".into(), (_, n) => format!("{n} games installed") };
            c.text(&about, R::new(b.x + 112.0, b.y + 66.0, b.w - 130.0, 26.0), regular(16), DIM, Align::Left);
            self.ring(c, b, 18.0, &h);
        }
        y + all.len().div_ceil(cols as usize) as f32 * 146.0
    }
}
