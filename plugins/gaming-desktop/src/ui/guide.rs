//! The compact guide the Home button opens over the traditional desktop: back to gaming mode, the last games, the volume.
use super::*;

pub const GUIDE_W: f32 = 420.0;
pub const GUIDE_H: f32 = 640.0;
const SEC: u32 = 50;

pub fn guide_size(k: f32) -> (u32, u32) { ((GUIDE_W * k).round() as u32, (GUIDE_H * k).round() as u32) }

impl Ui {
    pub fn draw_guide(&mut self, c: &Canvas) {
        self.begin(c, true);
        self.clip = R::new(0.0, 0.0, GUIDE_W, GUIDE_H);
        c.clear(SIDE);
        c.line(self.clip, 0.0, WHITE.a(0.14), 1.0);
        let (x, w) = (20.0, GUIDE_W - 40.0);
        c.text(&self.clock.0, R::new(x + 6.0, 20.0, 160.0, 40.0), bold(30), TEXT, Align::Left);
        c.text(&self.clock.1, R::new(x + 6.0, 58.0, 200.0, 20.0), regular(14), DIM, Align::Left);
        c.icon('\u{e7fc}', R::new(GUIDE_W - 56.0, 26.0, 30.0, 30.0), 22, if self.controller { ACCENT } else { WHITE.a(0.3) });
        self.item(c, R::new(x, 96.0, w, 56.0), Act::Gaming, '\u{e80f}', "Gaming desktop");
        self.item(c, R::new(x, 156.0, w, 56.0), Act::Go(Page::Library), '\u{e8f1}', "Library");
        c.text("Play again", R::new(x + 6.0, 228.0, w, 22.0), semibold(13), FAINT, Align::Left);
        let games: Vec<Game> = self.games.iter().filter(|g| g.installed).take(3).cloned().collect();
        if games.is_empty() { c.text("No installed games found yet", R::new(x + 6.0, 262.0, w, 40.0), regular(15), DIM, Align::Left) }
        for (i, g) in games.iter().enumerate() {
            let r = R::new(x, 256.0 + i as f32 * 72.0, w, 66.0);
            let l = self.hit(r, SEC, Act::Play(g.id.clone()));
            c.fill(r, 10.0, WHITE.a(0.05 + 0.08 * l.hot));
            let pic = R::new(r.x + 9.0, r.y + 8.0, 50.0, 50.0);
            c.fill(pic, 7.0, RAISED);
            self.picture(c, &format!("{}#cover", g.id), &g.cover, pic, 7.0, 1.0, 0.3);
            c.text(&g.name, R::new(r.x + 74.0, r.y + 10.0, r.w - 90.0, 24.0), semibold(16), TEXT, Align::Left);
            c.text(&ago_text(g.last_played, now()), R::new(r.x + 74.0, r.y + 34.0, r.w - 90.0, 20.0), regular(13), DIM, Align::Left);
            self.ring(c, r, 10.0, &l);
        }
        c.text("Volume", R::new(x + 6.0, 480.0, 200.0, 22.0), semibold(13), FAINT, Align::Left);
        for (dx, by, icon) in [(0.0, -5, '\u{e949}'), (w - 48.0, 5, '\u{e948}')] { self.button(c, R::new(x + dx, 508.0, 48.0, 44.0), SEC, Act::Volume(by), Some(icon), "", false) }
        let line = R::new(x + 64.0, 526.0, w - 172.0, 8.0);
        c.fill(line, 4.0, WHITE.a(0.12));
        if let Some(v) = self.side(false).level { c.fill(R { w: line.w * v as f32 / 100.0, ..line }, 4.0, TEXT) }
        c.text(&self.side(false).level.map_or("—".into(), |v| format!("{v}%")), R::new(line.right() + 4.0, 508.0, 44.0, 44.0), semibold(14), TEXT, Align::Right);
        let (act, name) = if self.gaming { (Act::Desktop, "Switch to desktop") } else { (Act::CloseGuide, "Close") };
        self.item(c, R::new(x, 568.0, w, 52.0), act, if self.gaming { '\u{e8fc}' } else { '\u{e711}' }, name);
        self.end();
    }

    fn item(&mut self, c: &Canvas, r: R, act: Act, icon: char, name: &str) {
        let l = self.hit(r, SEC, act);
        c.fill(r, 10.0, WHITE.a(0.05 + 0.08 * l.hot));
        c.icon(icon, R::new(r.x + 18.0, r.y, 24.0, r.h), 20, TEXT);
        c.text(name, R::new(r.x + 60.0, r.y, r.w - 70.0, r.h), semibold(16), TEXT, Align::Left);
        self.ring(c, r, 10.0, &l);
    }
}
