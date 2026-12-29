//! Discover: the chosen game over its picture, the row of games to choose from, and the four cards below it.
use super::*;

pub(super) const TILES: u32 = 20;
const CARDS: u32 = 25;
/// The left edge of the text; tiles and cards begin a little before it.
const EDGE_X: f32 = 84.0;
const SIDE_X: f32 = 61.0;
/// A tile, the chosen one, the gap between them.
const TILE: (f32, f32) = (201.0, 196.0);
pub(super) const BIG: (f32, f32) = (317.0, 230.0);
const BETWEEN: f32 = 21.0;
const ADD: f32 = 160.0;
const MOST: usize = 24;

impl Ui {
    /// What the row shows: installed games, the last played first; without any, those that could be installed.
    pub(super) fn row_games(&self) -> Vec<&Game> {
        let mut v: Vec<&Game> = self.games.iter().filter(|g| g.installed).take(MOST).collect();
        if v.is_empty() { v = self.games.iter().take(12).collect() }
        v
    }

    /// The game the page is about.
    pub(super) fn selected(&self) -> Option<&Game> {
        let row = self.row_games();
        self.chosen.as_ref().and_then(|id| row.iter().find(|g| g.id == *id)).or(row.first()).copied()
    }

    /// The controller's focus or the pointer on a tile chooses its game.
    fn choose_tile(&mut self) {
        let on = if self.pad { &self.view.focus } else { &self.view.hover };
        if self.popup.is_none() && let Some((TILES | STAR, Act::Play(id) | Act::Favorite(id))) = on && self.chosen.as_ref() != Some(id) { self.chosen = Some(id.clone()); self.busy.set(true) }
    }

    pub(super) fn discover(&mut self, c: &Canvas) {
        self.choose_tile();
        // drawn for 1080 units of height: squeezed into less, moved down a little in more
        let k = (self.height / 1080.0).clamp(0.66, 1.0);
        let down = (self.height - 1080.0).max(0.0) * 0.45;
        let at = |y: f32| y * k + down;
        let slide = 22.0 * (1.0 - self.enter);
        self.headline(c, &at, slide);
        self.tiles_row(c, at(582.0) + slide, k);
        self.cards(c, R::new(SIDE_X, at(753.0) + slide, self.width - 2.0 * SIDE_X, (112.0 * k).max(84.0)));
    }

    fn badge(&self, c: &Canvas, x: f32, y: f32, text: &str) {
        let f = semibold(14);
        let r = R::new(x, y, c.g.text_width(text, f) + 26.0, 31.0);
        c.fill(r, 15.5, accent().a(0.12));
        c.line(r, 15.5, accent().a(0.9), 1.5);
        c.text(text, r, f, accent().to(WHITE, 0.25), Align::Center);
    }

    pub(super) fn facts(g: &Game) -> String {
        let mut facts = vec![ago_text(g.last_played, now())];
        if g.minutes >= 60 { facts.push(format!("{} hours played", g.minutes / 60)) }
        if g.size > 0 { facts.push(size_text(g.size)) }
        facts.push(g.platform.name().into());
        facts.join("   ·   ")
    }

    /// Badge, name, facts. Returns where buttons go.
    pub(super) fn title_block(&mut self, c: &Canvas, g: &Game, x: f32, at: &dyn Fn(f32) -> f32, slide: f32) -> f32 {
        let badge = if !g.installed { "NOT INSTALLED" } else if g.last_played > 0 { "RECENTLY PLAYED" } else { "READY TO PLAY" };
        self.badge(c, x, at(184.0) + slide, badge);
        let room = (self.width * 0.58).min(1250.0);
        c.text(&g.name, R::new(x - 2.0, at(264.0) - 41.0 + slide, room, 82.0), bold(62), WHITE, Align::Left);
        c.text(&Ui::facts(g), R::new(x, at(319.0) - 15.0 + slide, room, 30.0), regular(20), TEXT.a(0.92), Align::Left);
        at(359.0) + slide
    }

    fn headline(&mut self, c: &Canvas, at: &dyn Fn(f32) -> f32, slide: f32) {
        let Some(g) = self.selected().cloned() else {
            let (title, text) = if self.scanning || !self.scanned { ("Looking for your games", "Steam, Battle.net, Xbox, Epic Games and GOG are being checked.") } else { ("Ready when you are", "No games were found on this PC. Install one with its launcher and scan again, or add a program yourself.") };
            self.badge(c, EDGE_X, at(184.0), "WELCOME");
            c.text(title, R::new(EDGE_X - 2.0, at(264.0) - 41.0, self.width - 200.0, 82.0), bold(62), WHITE, Align::Left);
            c.text(text, R::new(EDGE_X, at(319.0) - 15.0, self.width - 200.0, 30.0), regular(20), TEXT.a(0.92), Align::Left);
            if self.scanned && !self.scanning { self.button_at(c, EDGE_X, at(359.0) + 4.0, 11, Act::Scan, Some('\u{e895}'), "Scan PC games", true); }
            return;
        };
        let y = self.title_block(c, &g, EDGE_X, at, slide);
        let x = self.play_button(c, &g, EDGE_X, y);
        self.more_button(c, &g, x, y);
    }

    pub(super) fn play_button(&mut self, c: &Canvas, g: &Game, x: f32, y: f32) -> f32 {
        let (icon, name) = if g.installed { ('\u{e768}', "Play") } else { ('\u{e896}', "Install") };
        let f = bold(24);
        let r = R::new(x, y, c.g.text_width(name, f) + 98.0, 56.0);
        let l = self.hit(r, 11, Act::Play(g.id.clone()));
        c.fill(r, 14.0, rgb(0xf4f5f6).to(WHITE, l.hot));
        let ink = rgb(0x101113);
        c.icon(icon, R::new(r.x + 33.0, r.y, 24.0, r.h), 22, ink);
        c.text(name, R::new(r.x + 67.0, r.y, r.w - 70.0, r.h), f, ink, Align::Left);
        self.ring(c, r, 14.0, &l);
        r.right() + 21.0
    }

    pub(super) fn more_button(&mut self, c: &Canvas, g: &Game, x: f32, y: f32) -> f32 {
        let r = R::new(x, y, 60.0, 56.0);
        let l = self.hit(r, 11, Act::Open(popup::Popup::Game(g.id.clone())));
        self.glass(c, r, 16.0);
        c.fill(r, 16.0, WHITE.a(0.14 * l.hot));
        c.icon('\u{e712}', r, 24, TEXT);
        self.ring(c, r, 16.0, &l);
        r.right() + 21.0
    }

    /// `mid`: the height the tiles are centred on.
    fn tiles_row(&mut self, c: &Canvas, mid: f32, k: f32) {
        let games: Vec<Game> = self.row_games().into_iter().cloned().collect();
        let chosen = self.selected().map(|g| g.id.clone());
        let grown: Vec<f32> = games.iter().map(|g| {
            let to = if Some(&g.id) == chosen.as_ref() { 1.0 } else { 0.0 };
            let was = self.grown.get(&g.id).copied().unwrap_or(to);
            self.toward(was, to, 15.0, 0.004)
        }).collect();
        self.grown = games.iter().zip(&grown).filter(|(_, v)| **v > 0.0).map(|(g, v)| (g.id.clone(), *v)).collect();
        let size = |v: f32| ((TILE.0 + (BIG.0 - TILE.0) * v) * k, (TILE.1 + (BIG.1 - TILE.1) * v) * k);
        let all: f32 = grown.iter().map(|v| size(*v).0 + BETWEEN).sum::<f32>() + ADD * k;
        let mut s = self.lanes.get(&TILES).copied().unwrap_or_default();
        s.max = (all + 2.0 * SIDE_X - self.width).max(0.0);
        s.to = s.to.clamp(0.0, s.max);
        s.at = self.toward(s.at, s.to, 14.0, 0.4);
        self.lanes.insert(TILES, s);
        let clip = self.clip;
        // the outline and its glow need room above and below
        (self.clip, self.lane) = (R::new(0.0, mid - BIG.1 * k / 2.0 - 20.0, self.width, BIG.1 * k + 40.0), Some(TILES));
        let mut x = SIDE_X - s.at;
        for (g, v) in games.iter().zip(&grown) {
            let (w, h) = size(*v);
            self.tile_of(c, g, R::new(x, mid - h / 2.0, w, h), *v, k);
            x += w + BETWEEN;
        }
        let h = TILE.1 * k;
        let r = R::new(x, mid - h / 2.0, ADD * k, h);
        let l = self.hit(r, TILES, Act::Add { game: true });
        self.glass(c, r, 16.0);
        c.fill(r, 16.0, WHITE.a(0.10 * l.hot));
        c.icon('\u{e710}', R::new(r.x, r.y + h * 0.26, r.w, 44.0), 30, TEXT);
        c.text("Add Game", R::new(r.x, r.y + h * 0.26 + 48.0, r.w, 28.0), semibold(20), TEXT, Align::Center);
        self.ring(c, r, 16.0, &l);
        (self.clip, self.lane) = (clip, None);
    }

    fn tile_of(&mut self, c: &Canvas, g: &Game, r: R, big: f32, scale: f32) {
        let l = self.hit(r, TILES, Act::Play(g.id.clone()));
        let star = R::new(r.right() - 38.0 - 10.0 * big, r.y + 8.0 * big, 38.0 + 2.0 * big, 38.0 + 2.0 * big);
        let s = self.hit(star, STAR, Act::Favorite(g.id.clone()));
        if r.right() < -40.0 || r.x > self.width + 40.0 { return }
        let k = 16.0;
        if !self.s.reduced { c.fill(R { y: r.y + 4.0, ..r }.grow(4.0), k + 4.0, rgb(0).a(0.22)) }
        c.fade(r, k, &[(0.0, look::tint()), (1.0, bg())], false);
        let small = R::new(r.x, r.y, TILE.0 * scale, TILE.1 * scale);
        // loaded in the size of each state, drawn in the size of this moment
        if big < 1.0 && let Some((b, icon, a)) = self.bitmap(c, &format!("{}#tile", g.id), &g.cover, small) { self.fit(c, &b, icon, r, k, a, 0.35) }
        if big > 0.0 {
            let full = R::new(r.x, r.y, BIG.0 * scale, BIG.1 * scale);
            match self.bitmap(c, &format!("{}#wide", g.id), &g.wide, full) {
                Some((b, icon, a)) => self.fit(c, &b, icon, r, k, a * big, 0.5),
                None => if let Some((b, icon, a)) = self.bitmap(c, &format!("{}#tile", g.id), &g.cover, small) { self.fit(c, &b, icon, r, k, a, 0.35) }
            }
        }
        // the large picture has the name on it, a cover cut to a square may not
        let name = if self.named(c, g, scale) { 1.0 - big } else { 1.0 };
        if name > 0.0 {
            c.fade(r, k, &[(0.0, bg().a(0.0)), (0.55, bg().a(0.08 * name)), (0.80, bg().a(0.78 * name)), (1.0, bg().a(0.92 * name))], false);
            c.text(&g.name, R::new(r.x + 14.0, r.bottom() - 42.0, r.w - 28.0, 30.0), semibold(17), TEXT.a(name), Align::Left);
        }
        c.line(r, k, WHITE.a(0.16), 1.0);
        let fav = self.s.is_favorite(&g.id);
        if fav || big > 0.5 || l.hot > 0.1 || s.hot > 0.1 || !self.pad {
            c.fill(star, 9.0, rgb(0x20242b).a(0.62 + 0.3 * s.hot));
            c.icon(if fav { '\u{e735}' } else { '\u{e734}' }, star, 19, if fav { WHITE } else { TEXT.a(0.9) });
        }
        self.glow(c, r.grow(4.0 * big), k + 4.0, big * if l.focus || !self.pad { 1.0 } else { 0.55 });
    }

    fn fit(&self, c: &Canvas, b: &Bitmap, icon: bool, r: R, k: f32, a: f32, focus: f32) {
        if icon {
            let side = (r.w.min(r.h) * 0.46).min(112.0);
            c.image(b, R::new(r.x + (r.w - side) / 2.0, r.y + (r.h - side) / 2.0 - 10.0, side, side), 0.0, a, 1.0, 0.5);
        } else { c.image(b, r, k, a, 1.0, focus) }
    }

    /// Its large picture is there and has the name on it: that is certain only for Steam's.
    fn named(&self, c: &Canvas, g: &Game, scale: f32) -> bool {
        let px = |v: f32| (v * scale * c.scale).round().max(1.0) as u32;
        self.shown.get(&art::Key { id: format!("{}#wide", g.id), w: px(BIG.0), h: px(BIG.1) }).is_some_and(|s| s.bitmap.is_some() && !s.icon) && g.platform == Platform::Steam
    }

    fn cards(&mut self, c: &Canvas, r: R) {
        let gap = 29.0_f32.min(self.width * 0.015);
        let w = (r.w - 3.0 * gap) / 4.0;
        let platforms = if self.launchers.is_empty() { "No launcher found".into() } else { self.launchers.iter().map(|l| l.name).collect::<Vec<_>>().join(" • ") };
        let on = self.boost.on();
        let boost = if self.boost.quiet() { "Optimize for performance".into() } else { self.boost.text() };
        let cards: [(Act, char, &str, String); 4] = [
            (Act::Boost, '\u{e945}', "Gaming Mode", boost),
            (Act::Go(Page::Perf), '\u{e9d9}', "Performance", "CPU • GPU • RAM • VRAM".into()),
            (Act::Go(Page::Look), '\u{e790}', "Customize", "Themes • Backgrounds • Layout".into()),
            (Act::Go(Page::Platforms), '\u{e81e}', "Game Platforms", platforms),
        ];
        for (i, (act, icon, name, about)) in cards.into_iter().enumerate() {
            let b = R::new(r.x + i as f32 * (w + gap), r.y, w, r.h);
            let l = self.hit(b, CARDS, act);
            self.glass(c, b, 22.0);
            c.fill(b, 22.0, WHITE.a(0.09 * l.hot));
            c.icon(icon, R::new(b.x + 26.0, b.y, 48.0, b.h), 40, if i == 0 && on { accent() } else { TEXT });
            let (x, end) = (b.x + 93.0, if i == 0 { 104.0 } else { 18.0 });
            c.text(name, R::new(x, b.y + b.h / 2.0 - 32.0, b.right() - x - end, 32.0), semibold(22), TEXT, Align::Left);
            c.text(&about, R::new(x, b.y + b.h / 2.0 + 3.0, b.right() - x - end, 26.0), regular(18), TEXT.a(0.74), Align::Left);
            if i == 0 { self.toggle(c, R::new(b.right() - 98.0, b.y + b.h / 2.0 - 19.0, 68.0, 38.0), on) }
            self.ring(c, b, 22.0, &l);
        }
    }

    /// The large switch of the reference.
    pub(super) fn toggle(&self, c: &Canvas, r: R, on: bool) {
        let k = r.h / 2.0;
        if on && !self.s.reduced { for (d, a) in [(8.0, 0.06), (4.0, 0.12)] { c.fill(r.grow(d), k + d, accent().a(a)) } }
        c.fill(r, k, if on { accent() } else { WHITE.a(0.22) });
        c.dot(if on { r.right() - k } else { r.x + k }, r.y + k, k - 3.5, WHITE);
    }
}
