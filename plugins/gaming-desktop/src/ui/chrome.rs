//! What stays round every page: the sidebar and the messages.
use super::*;

pub(super) const SEC: u32 = 1;

impl Ui {
    pub(super) fn sidebar(&mut self, c: &Canvas, r: R) {
        self.clip = r;
        (self.lane, self.paged) = (None, false);
        c.fill(r, 0.0, SIDE);
        c.fill(R::new(r.right() - 1.0, 0.0, 1.0, r.h), 0.0, EDGE);
        let (x, w) = (14.0, r.w - 28.0);
        c.fill(R::new(24.0, 24.0, 34.0, 34.0), 9.0, WHITE.a(0.1));
        c.icon('\u{e7fc}', R::new(24.0, 24.0, 34.0, 34.0), 19, TEXT);
        c.text("Gaming Desktop", R::new(70.0, 24.0, w - 60.0, 34.0), semibold(17), TEXT, Align::Left);

        let mut y = 84.0;
        for (p, icon, name) in [(Page::Discover, '\u{e80f}', "Discover"), (Page::Library, '\u{e8f1}', "Library"), (Page::Apps, '\u{e71d}', "Tools & Apps")] {
            let on = self.page == p || (p == Page::Library && matches!(self.page, Page::Game(_)));
            self.row(c, R::new(x, y, w, 46.0), Act::Go(p), icon, name, on);
            y += 50.0;
        }

        // the bottom is laid out first: the tiles get what is left
        let mut b = r.h - 20.0 - 46.0;
        self.row(c, R::new(x, b, w - 54.0, 46.0), Act::Desktop, '\u{e8fc}', "Switch to desktop", false);
        let gear = R::new(x + w - 46.0, b, 46.0, 46.0);
        let l = self.hit(gear, SEC, Act::Go(Page::Settings));
        c.fill(gear, 10.0, WHITE.a(if matches!(self.page, Page::Settings | Page::Audio | Page::Weather) { 0.12 } else { 0.07 * l.hot }));
        c.icon('\u{e713}', gear, 18, DIM.to(TEXT, l.hot));
        self.ring(c, gear, 10.0, &l);
        b -= 50.0;
        let scan = if self.scanning { "Scanning…" } else { "Scan PC games" };
        self.row(c, R::new(x, b, w, 46.0), Act::Scan, '\u{e895}', scan, false);
        b -= 50.0;
        let update = self.updates.label();
        self.row(c, R::new(x, b, w, 46.0), Act::Update(UpdateAct::Start), '\u{e777}', &update, self.page == Page::Updates);
        b -= 14.0;
        let shown = self.drives.len().min(3);
        for d in self.drives[..shown].iter().rev() {
            b -= 52.0;
            let used = (d.total - d.free) as f64 / d.total as f64;
            c.text(&format!("Storage {}", d.name), R::new(26.0, b, 110.0, 20.0), semibold(13), DIM, Align::Left);
            c.text(&format!("{} free", size_text(d.free)), R::new(110.0, b, r.w - 136.0, 20.0), regular(13), DIM, Align::Right);
            let line = R::new(26.0, b + 28.0, r.w - 52.0, 6.0);
            c.fill(line, 3.0, WHITE.a(0.1));
            c.fill(R { w: (line.w * used as f32).max(6.0), ..line }, 3.0, if used > 0.9 { rgb(0xe5684f) } else { ACCENT });
        }
        c.fill(R::new(24.0, b - 14.0, r.w - 48.0, 1.0), 0.0, EDGE);
        b -= 14.0;

        self.stats(c, R::new(x, y + 14.0, w, b - y - 28.0));
    }

    fn row(&mut self, c: &Canvas, r: R, act: Act, icon: char, name: &str, on: bool) {
        let l = self.hit(r, SEC, act);
        c.fill(r, 10.0, WHITE.a(if on { 0.12 } else { 0.07 * l.hot }));
        if on { c.fill(R::new(r.x, r.y + 13.0, 3.0, r.h - 26.0), 1.5, ACCENT) }
        let ink = if on { TEXT } else { DIM.to(TEXT, l.hot) };
        c.icon(icon, R::new(r.x + 14.0, r.y, 22.0, r.h), 18, ink);
        c.text(name, R::new(r.x + 50.0, r.y, r.w - 56.0, r.h), semibold(15), ink, Align::Left);
        self.ring(c, r, 10.0, &l);
    }

    pub(super) fn message(&mut self, c: &Canvas) {
        let Some((t, since)) = &self.note else { return };
        let a = if self.animated() { (since.elapsed().as_secs_f32() / 0.18).min(1.0) } else { 1.0 };
        if a < 1.0 { self.busy.set(true) }
        let w = c.g.text_width(t, semibold(16)).min(900.0) + 56.0;
        let r = R::new(SIDEBAR + (self.width - SIDEBAR - w) / 2.0, self.height - BAR - 74.0 + 10.0 * (1.0 - a), w, 52.0);
        c.fill(r, 12.0, rgb(0x2a2d33).a(a));
        c.line(r, 12.0, WHITE.a(0.16 * a), 1.0);
        c.text(t, R::new(r.x + 28.0, r.y, r.w - 54.0, r.h), semibold(16), TEXT.a(a), Align::Left);
    }
}
