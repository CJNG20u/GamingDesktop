//! Pieces used on several pages: pictures, buttons, a game's card, an app's tile.
use super::*;

impl Ui {
    /// A picture for `r`, asked for in exactly its size on the screen. Fades in when it arrives. False = nothing (yet).
    pub(super) fn picture(&mut self, c: &Canvas, id: &str, art: &Art, r: R, k: f32, zoom: f32, focus: f32) -> bool {
        let Some((b, icon, a)) = self.bitmap(c, id, art, r) else { return false };
        if icon {
            let side = (r.w.min(r.h) * 0.5).min(128.0);
            c.image(&b, R::new(r.x + (r.w - side) / 2.0, r.y + (r.h - side) / 2.0, side, side), 0.0, a, 1.0, 0.5);
        } else { c.image(&b, r, k, a, zoom, focus) }
        !icon
    }

    pub(super) fn bitmap(&mut self, c: &Canvas, id: &str, art: &Art, r: R) -> Option<(Bitmap, bool, f32)> {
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

    pub(super) fn button(&mut self, c: &Canvas, r: R, sec: u32, act: Act, icon: Option<char>, label: &str, strong: bool) {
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
    pub(super) fn button_at(&mut self, c: &Canvas, x: f32, y: f32, sec: u32, act: Act, icon: Option<char>, label: &str, strong: bool) -> f32 {
        let w = c.g.text_width(label, semibold(16)) + if icon.is_some() { 30.0 } else { 0.0 } + if label.is_empty() { 18.0 } else { 44.0 };
        self.button(c, R::new(x, y, w, 48.0), sec, act, icon, label, strong);
        x + w + 12.0
    }

    pub(super) fn card(&mut self, c: &Canvas, g: &Game, r: R, sec: u32) {
        if r.x > self.clip.right() + 300.0 || r.right() < self.clip.x - 300.0 || r.y > self.clip.bottom() || r.bottom() < self.clip.y {
            self.hit(r, sec, Act::Go(Page::Game(g.id.clone()))); // off the screen: the controller can still go there
            return;
        }
        let l = self.hit(r, sec, Act::Go(Page::Game(g.id.clone())));
        let k = 10.0;
        let cover = R::new(r.x, r.y, r.w, r.h - 56.0);
        c.fade(cover, k, &[(0.0, raised()), (1.0, panel())], false);
        self.picture(c, &format!("{}#cover", g.id), &g.cover, cover, k, 1.0 + 0.04 * l.hot, 0.5);
        if !g.installed {
            c.fill(cover, k, bg().a(0.45));
            let b = R::new(cover.x + 10.0, cover.bottom() - 38.0, cover.w - 20.0, 28.0);
            c.fill(b, 7.0, bg().a(0.82));
            c.text("Not installed", b, semibold(13), TEXT, Align::Center);
        }
        if self.s.is_favorite(&g.id) {
            c.dot(cover.right() - 22.0, cover.y + 22.0, 14.0, bg().a(0.75));
            c.icon('\u{eb52}', R::new(cover.right() - 36.0, cover.y + 8.0, 28.0, 28.0), 14, WHITE);
        }
        c.line(cover, k, WHITE.a(0.08 + 0.5 * l.hot), 1.0 + l.hot);
        self.ring(c, cover, k, &l);
        c.text(&g.name, R::new(r.x + 2.0, cover.bottom() + 8.0, r.w - 4.0, 24.0), semibold(16), TEXT, Align::Left);
        c.text(&ago_text(g.last_played, now()), R::new(r.x + 2.0, cover.bottom() + 31.0, r.w - 4.0, 20.0), regular(14), DIM, Align::Left);
    }

    pub(super) fn app_tile(&mut self, c: &Canvas, a: &AppRow, r: R, sec: u32) {
        let l = self.hit(r, sec, Act::RunApp(a.row.clone()));
        if r.y > self.clip.bottom() || r.bottom() < self.clip.y { return }
        c.fill(r, 10.0, panel().to(raised(), l.hot));
        c.line(r, 10.0, EDGE, 1.0);
        let side = R::new(r.x + 16.0, r.y + (r.h - 36.0) / 2.0, 36.0, 36.0);
        let art = Art { icon: Some(a.row.clone()), ..Default::default() };
        if let Some((b, _, alpha)) = self.bitmap(c, &a.row, &art, side) { c.image(&b, side, 0.0, alpha, 1.0, 0.5) }
        c.text(&a.name, R::new(r.x + 66.0, r.y, r.w - 80.0, r.h), semibold(15), TEXT, Align::Left);
        self.ring(c, r, 10.0, &l);
    }
}
