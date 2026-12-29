//! The two panels at the bottom: how busy the PC is, and what the buttons do. Discover has neither: only games and the top bar.
use super::*;

pub(super) const LOW: f32 = 76.0;

impl Ui {
    /// How far both are above the bottom edge: over the taskbar when that is always there, away while it comes up by itself.
    fn panels_at(&self) -> Option<(f32, f32)> {
        let y = self.height - 32.0 - LOW;
        if self.s.bar == 1 { return Some((y - 62.0 * (self.height / 1080.0).min(1.0), 1.0)) }
        (self.bar < 0.98).then_some((y + 30.0 * self.bar, 1.0 - self.bar))
    }

    pub(super) fn panels(&mut self, c: &Canvas) {
        if self.page == Page::Discover { return }
        let Some((y, a)) = self.panels_at() else { return };
        if a < 1.0 { c.open_faded(R::new(0.0, y - 20.0, self.width, LOW + 60.0), a) }
        let left = if self.s.stats && self.page != Page::Perf { self.load_panel(c, y) } else { 0.0 }; // that page shows the same in large
        if self.s.hints { self.hints_panel(c, y, left) }
        if a < 1.0 { c.close_faded() }
    }

    /// Whether anything on the screen says how busy the PC is. Otherwise nobody has to measure it.
    pub fn shows_load(&self) -> bool { self.guide_open || self.page == Page::Perf || (self.s.stats && self.page != Page::Discover) }

    fn load_panel(&mut self, c: &Canvas, y: f32) -> f32 {
        let now = self.perf.now();
        let r = R::new(34.0, y, 4.0 * 150.0 + 48.0, LOW);
        self.dark_glass(c, r, LOW / 2.0);
        for (i, (icon, name, value)) in [('\u{e950}', "CPU", now.cpu), ('\u{f211}', "GPU", now.gpu), ('\u{e964}', "RAM", now.ram), ('\u{e7f4}', "VRAM", now.vram)].into_iter().enumerate() {
            let x = r.x + 38.0 + i as f32 * 152.0;
            c.icon(icon, R::new(x, r.y, 36.0, r.h), 28, TEXT.a(0.92));
            c.text(name, R::new(x + 48.0, r.y + 14.0, 90.0, 22.0), regular(17), TEXT.a(0.82), Align::Left);
            c.text(&stats::percent(value), R::new(x + 48.0, r.y + 36.0, 90.0, 26.0), semibold(20), TEXT, Align::Left);
        }
        r.right()
    }

    /// What A, B and Menu do now, in the words of the device that was used last.
    pub(super) fn hint_keys(&self) -> [(&'static str, &'static str); 3] {
        let select = match self.focus_act() { Some(Act::Play(id)) if self.game(id).is_some_and(|g| g.installed) => "Play", _ => "Select" };
        let keys = if self.padded() { ["A", "B", "\u{2261}"] } else if self.pad { ["Enter", "Esc", "Menu"] } else { ["Click", "Esc", "Right-click"] };
        [(keys[0], select), (keys[1], "Back"), (keys[2], "Options")]
    }

    fn hints_panel(&mut self, c: &Canvas, y: f32, left: f32) {
        let color = |k: &str| match k { "A" => rgb(0x35b558), "B" => rgb(0xe2574c), _ => WHITE.a(0.16) };
        let keys = self.hint_keys();
        let f = regular(20);
        let cap = |k: &str| if k.chars().count() == 1 { 30.0 } else { c.g.text_width(k, semibold(15)) + 20.0 };
        let w = keys.iter().map(|k| cap(k.0) + 10.0 + c.g.text_width(k.1, f) + 32.0).sum::<f32>() + 42.0;
        let r = R::new(self.width - 32.0 - w, y, w, LOW);
        if r.x < left + 12.0 { return }
        self.dark_glass(c, r, LOW / 2.0);
        let mut x = r.x + 37.0;
        for (key, what) in keys {
            let b = R::new(x, r.y + (LOW - 30.0) / 2.0, cap(key), 30.0);
            c.fill(b, if b.w > 30.0 { 8.0 } else { 15.0 }, color(key));
            c.text(key, b, if b.w > 30.0 { semibold(15) } else { bold(18) }, WHITE, Align::Center);
            c.text(what, R::new(b.right() + 10.0, r.y, 200.0, LOW), f, TEXT, Align::Left);
            x = b.right() + 10.0 + c.g.text_width(what, f) + 32.0;
        }
    }

    pub(super) fn focus_act(&self) -> Option<&Act> { (if self.pad { &self.view.focus } else { &self.view.hover }).as_ref().map(|f| &f.1) }

    pub(super) fn message(&mut self, c: &Canvas) {
        let Some((t, since)) = &self.note else { return };
        let (t, a) = (t.clone(), if self.animated() { (since.elapsed().as_secs_f32() / 0.18).min(1.0) } else { 1.0 });
        if a < 1.0 { self.busy.set(true) }
        let w = c.g.text_width(&t, semibold(17)).min(self.width - 200.0) + 60.0;
        let r = R::new((self.width - w) / 2.0, TOP_NOTE + 10.0 * a, w, 54.0);
        c.open_faded(r.grow(16.0), a);
        self.glass_a(c, r, 27.0, 0.72);
        c.text(&t, R::new(r.x + 30.0, r.y, r.w - 56.0, r.h), semibold(17), TEXT, Align::Left);
        c.close_faded();
    }
}
/// Messages come below the tabs: nothing they cover there can be pressed.
const TOP_NOTE: f32 = 100.0;
