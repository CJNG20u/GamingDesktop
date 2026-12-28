//! What stays round every page: the sidebar, the taskbar and the messages.
use super::*;

const SEC: u32 = 1;
pub(super) const SEC_BAR: u32 = 2;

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

        // the bottom is laid out first: the quick launch list gets what is left
        let mut b = r.h - 20.0 - 46.0;
        self.row(c, R::new(x, b, w - 54.0, 46.0), Act::Desktop, '\u{e8fc}', "Switch to desktop", false);
        let gear = R::new(x + w - 46.0, b, 46.0, 46.0);
        let l = self.hit(gear, SEC, Act::Go(Page::Settings));
        c.fill(gear, 10.0, WHITE.a(if self.page == Page::Settings { 0.12 } else { 0.07 * l.hot }));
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

        let quick: Vec<Game> = {
            let ready = || self.games.iter().filter(|g| g.installed);
            ready().filter(|g| self.s.is_favorite(&g.id)).chain(ready().filter(|g| !self.s.is_favorite(&g.id))).take(((b - y - 48.0) / 50.0).max(0.0) as usize).take(8).cloned().collect()
        };
        if quick.is_empty() { return }
        y += 18.0;
        c.text("Quick launch", R::new(26.0, y, w, 20.0), semibold(13), FAINT, Align::Left);
        y += 30.0;
        for g in &quick {
            let line = R::new(x, y, w, 46.0);
            let l = self.hit(line, SEC, Act::Play(g.id.clone()));
            c.fill(line, 10.0, WHITE.a(0.07 * l.hot));
            let pic = R::new(line.x + 10.0, line.y + 6.0, 34.0, 34.0);
            c.fill(pic, 7.0, RAISED);
            self.picture(c, &format!("{}#cover", g.id), &g.cover, pic, 7.0, 1.0, 0.3);
            c.text(&g.name, R::new(line.x + 56.0, line.y, line.w - 86.0, line.h), regular(15), DIM.to(TEXT, 0.6 + 0.4 * l.hot), Align::Left);
            c.icon('\u{e768}', R::new(line.right() - 30.0, line.y, 20.0, line.h), 13, WHITE.a(l.hot));
            self.ring(c, line, 10.0, &l);
            y += 50.0;
        }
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

    /// The centred bar at the bottom. With auto-hide it stays away until the pointer or the focus comes to it.
    pub(super) fn taskbar(&mut self, c: &Canvas) {
        let wanted = !self.s.hide_bar || (!self.pad && self.mouse.1 > self.height - if self.bar > 0.5 { BAR } else { 10.0 }) || (self.pad && self.view.focus.as_ref().is_some_and(|f| f.0 == SEC_BAR));
        self.bar = self.toward(self.bar, if wanted { 1.0 } else { 0.0 }, 14.0, 0.004);
        let wins: Vec<system::Win> = self.windows.iter().take(9).cloned().collect();
        let (h, cell) = (58.0, 48.0);
        let w = 3.0 * cell + if wins.is_empty() { 0.0 } else { 17.0 + wins.len() as f32 * cell } + 17.0 + 150.0 + 20.0;
        let area = R::new(SIDEBAR + (self.width - SIDEBAR - w) / 2.0, self.height - (h + 14.0) * self.bar, w, h);
        (self.lane, self.paged, self.clip) = (None, false, R::new(0.0, 0.0, self.width, self.height));
        c.fill(area, 16.0, rgb(0x1b1d21));
        c.line(area, 16.0, WHITE.a(0.12), 1.0);
        let mut x = area.x + 10.0;
        let y = area.y + (h - 44.0) / 2.0;
        for (act, icon, on) in [(Act::Go(Page::Discover), '\u{e80f}', self.page == Page::Discover), (Act::Go(Page::Library), '\u{e8f1}', self.page == Page::Library), (Act::Search, '\u{e721}', self.page == Page::Search)] {
            let r = R::new(x + 2.0, y, 44.0, 44.0);
            let l = self.hit(r, SEC_BAR, act);
            c.fill(r, 11.0, WHITE.a(if on { 0.13 } else { 0.09 * l.hot }));
            c.icon(icon, r, 19, if on { TEXT } else { DIM.to(TEXT, l.hot) });
            self.ring(c, r, 11.0, &l);
            x += cell;
        }
        let split = |x: &mut f32| { c.fill(R::new(*x + 8.0, area.y + 16.0, 1.0, h - 32.0), 0.0, WHITE.a(0.14)); *x += 17.0 };
        if !wins.is_empty() {
            split(&mut x);
            for win in &wins {
                let r = R::new(x + 2.0, y, 44.0, 44.0);
                let l = self.hit(r, SEC_BAR, Act::Window(win.hwnd));
                c.fill(r, 11.0, WHITE.a(0.09 * l.hot));
                let ico = R::new(r.x + 8.0, r.y + 6.0, 28.0, 28.0);
                let art = Art { icon: Some(win.exe.clone()), ..Default::default() };
                if let Some((b, _, a)) = self.bitmap(c, &win.exe, &art, ico) { c.image(&b, ico, 0.0, a, 1.0, 0.5) }
                c.fill(R::new(r.x + 17.0, r.bottom() - 5.0, 10.0, 3.0), 1.5, WHITE.a(0.55));
                if l.hot > 0.5 {
                    let tw = c.g.text_width(&win.title, regular(14)).min(420.0) + 28.0;
                    let tip = R::new((r.x + 22.0 - tw / 2.0).clamp(8.0, self.width - tw - 8.0), area.y - 46.0, tw, 34.0);
                    c.fill(tip, 8.0, RAISED);
                    c.line(tip, 8.0, WHITE.a(0.12), 1.0);
                    c.text(&win.title, R::new(tip.x + 14.0, tip.y, tip.w - 26.0, tip.h), regular(14), TEXT, Align::Left);
                }
                self.ring(c, r, 11.0, &l);
                x += cell;
            }
        }
        split(&mut x);
        c.icon('\u{e7fc}', R::new(x + 6.0, area.y, 24.0, h), 18, if self.controller { ACCENT } else { WHITE.a(0.3) });
        c.text(&self.clock.0, R::new(x + 44.0, area.y + 9.0, 100.0, 22.0), semibold(16), TEXT, Align::Right);
        c.text(&self.clock.1, R::new(x + 34.0, area.y + 30.0, 110.0, 18.0), regular(13), DIM, Align::Right);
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
