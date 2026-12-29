//! The picture behind everything: the chosen game's, the person's own, or the plain hills. A new one fades in over the old
//! one, and the glass panels show its frosted copy.
use super::*;
use crate::{backdrop::{self, SCENE}, look};
use std::time::Duration;

/// The selection has to rest this long: running along the row loads nothing.
const REST: Duration = Duration::from_millis(140);
const FADE: f32 = 0.45;
/// The plain hills: their name, with the theme and the accent they were made in.
const PLAIN: &str = "plain";

pub struct Scene { now: Option<String>, old: Option<String>, since: Instant, want: String, asked: Instant, /// What the glass shows in this frame.
    glass: Vec<(Bitmap, f32)> }
impl Default for Scene { fn default() -> Self { Scene { now: None, old: None, since: Instant::now(), want: String::new(), asked: Instant::now(), glass: vec![] } } }

impl Ui {
    /// The game whose picture is wanted.
    fn scene_game(&self) -> Option<&Game> { match &self.page { Page::Game(id) => self.game(id), _ => self.selected() } }

    #[cfg(test)]
    pub(super) fn scene_now(&self) -> Option<String> { self.scene.now.clone() }

    fn plain(&self) -> String { format!("{PLAIN}{}-{}", self.s.theme, self.s.accent) }

    fn wanted_scene(&self) -> (String, Art) {
        match self.s.backdrop {
            0 => self.scene_game().map_or((self.plain(), Art::default()), |g| (g.id.clone(), Art { icon: None, ..g.hero.clone() })),
            1 if self.s.picture.is_some() => { let f = self.s.picture.clone().unwrap(); (format!("own:{f}"), Art { files: vec![f.into()], ..Default::default() }) }
            _ => (self.plain(), Art::default()),
        }
    }

    fn scene_keys(&self, c: &Canvas, id: &str) -> [art::Key; 2] {
        // behind dark fades nobody sees more than this; a 4K copy would take 33 MB
        let most = if self.s.reduced { 720.0 } else { 1440.0 };
        let (w, h) = (self.width * c.scale, self.height * c.scale);
        let k = (most / h).min(1.0);
        let picture = art::Key { id: format!("{id}{SCENE}"), w: (w * k) as u32, h: (h * k) as u32 };
        let glass = backdrop::glass_of(&picture);
        [picture, glass]
    }

    /// Whether it is loaded, and then whether there is a picture. Asks for it otherwise.
    fn scene_state(&mut self, c: &Canvas, id: &str, art: &Art) -> Option<bool> {
        let keys = self.scene_keys(c, id);
        if id.starts_with(PLAIN) && !self.shown.contains_key(&keys[0]) {
            let glow = look::accent().to(rgb(0x5a6f95), 0.62).0;
            for (i, k) in keys.iter().enumerate() {
                let p = backdrop::hills(if i == 0 { 640 } else { k.w }, if i == 0 { (640.0 * self.height / self.width) as u32 } else { k.h }, look::bg().0, glow);
                self.shown.insert(k.clone(), Shown { bitmap: c.upload(&p), icon: false, used: self.frame, since: self.last });
            }
        }
        let mut good = true;
        for k in &keys {
            let Some(s) = self.shown.get_mut(k) else {
                // the copy comes just before its picture; alone the picture is a leftover, and both are made again
                if self.shown.remove(&keys[0]).is_some() { self.loader.drop(&keys[0]) }
                self.loader.ask(&keys[0], art);
                self.loader.keep(vec![keys[1].clone()]);
                return None;
            };
            s.used = self.frame;
            good &= s.bitmap.is_some() && !s.icon;
        }
        Some(good)
    }

    pub(super) fn scene(&mut self, c: &Canvas) {
        let (id, art) = self.wanted_scene();
        if id != self.scene.want { (self.scene.want, self.scene.asked) = (id.clone(), Instant::now()) }
        let resting = self.scene.now.is_some() && self.scene.now.as_ref() != Some(&id) && self.animated() && self.scene.asked.elapsed() < REST;
        if resting { self.busy.set(true) } else {
            let id = match self.scene_state(c, &id, &art) {
                Some(true) => Some(id),
                // no picture of this game anywhere, or none yet at all: the hills
                Some(false) => Some(self.plain()),
                None if self.scene.now.is_none() => Some(self.plain()),
                None => None,
            };
            if let Some(id) = id && self.scene.now.as_ref() != Some(&id) {
                self.scene_state(c, &id, &Art::default());
                self.scene.old = self.scene.now.replace(id);
                self.scene.since = Instant::now();
            }
        }
        let all = R::new(0.0, 0.0, self.width, self.height);
        let new = if self.animated() && !self.s.reduced && self.scene.old.is_some() { (self.scene.since.elapsed().as_secs_f32() / FADE).min(1.0) } else { 1.0 };
        let new = new * new * (3.0 - 2.0 * new);
        if new < 1.0 { self.busy.set(true) } else if self.scene.old.take().is_some() { self.forget_scenes() }
        self.scene.glass.clear();
        for (id, a) in [(self.scene.old.clone(), 1.0), (self.scene.now.clone(), new)] {
            let Some(id) = id else { continue };
            let [picture, glass] = self.scene_keys(c, &id);
            if !self.shown.contains_key(&picture) { self.scene_state(c, &id, &art); } // the window has another size now
            let frame = self.frame;
            let mut get = |k: &art::Key| self.shown.get_mut(k).and_then(|s| { s.used = frame; s.bitmap.clone() });
            let (picture, glass) = (get(&picture), get(&glass));
            if let Some(b) = picture { c.image(&b, all, 0.0, a, 1.0, 0.5) }
            if let Some(b) = glass { self.scene.glass.push((b, a)) }
        }
        // dark where text and panels are
        let first = self.page == Page::Discover;
        if !first { c.fill(all, 0.0, bg().a(if matches!(self.page, Page::Game(_)) { 0.30 } else { 0.74 })) }
        c.fade(all, 0.0, &[(0.0, bg().a(0.80)), (0.30, bg().a(0.46)), (0.62, bg().a(0.0))], true);
        c.fade(all, 0.0, &[(0.0, bg().a(0.55)), (0.16, bg().a(0.05)), (0.42, bg().a(0.10)), (0.72, bg().a(0.62)), (1.0, bg().a(0.90))], false);
    }

    /// Only the one that is shown stays in memory.
    fn forget_scenes(&mut self) {
        let keep = [self.scene.now.clone().unwrap_or_default(), self.scene.want.clone()];
        let gone: Vec<art::Key> = self.shown.keys().filter(|k| k.id.strip_suffix(SCENE).or_else(|| k.id.strip_suffix(backdrop::GLASS)).is_some_and(|id| keep.iter().all(|x| x != id))).cloned().collect();
        for k in gone { self.shown.remove(&k); self.loader.drop(&k) }
    }

    /// A floating panel: the frosted picture behind it, a dark tint, light along the upper edge, a soft shadow.
    pub(super) fn glass(&self, c: &Canvas, r: R, k: f32) { self.glass_a(c, r, k, 0.52) }
    /// The bars at the edges: as dark as the picture is there, or darker still where a page covers it.
    pub(super) fn dark_glass(&self, c: &Canvas, r: R, k: f32) { self.glass_a(c, r, k, if self.page == Page::Discover { 0.70 } else { 0.82 }) }
    pub(super) fn glass_a(&self, c: &Canvas, r: R, k: f32, tint: f32) {
        if self.s.reduced || self.scene.glass.is_empty() {
            c.fill(r, k, look::tint().a(0.94));
            c.line(r, k, WHITE.a(0.16), 1.0);
            return;
        }
        for (d, a) in [(9.0, 0.05), (6.0, 0.06), (3.0, 0.08)] { c.fill(R { y: r.y + 3.0, ..r }.grow(d), k + d, rgb(0).a(a)) }
        for (b, a) in &self.scene.glass { c.part(b, R::new(0.0, 0.0, self.width, self.height), r, k, *a, 1.0, 0.5) }
        c.fill(r, k, look::tint().a(tint));
        c.fade(r, k, &[(0.0, WHITE.a(0.10)), (0.45, WHITE.a(0.03)), (1.0, WHITE.a(0.05))], false);
        c.line(r, k, WHITE.a(0.20), 1.2);
    }

    /// The green outline of what is chosen, with its glow. `much` 0 to 1.
    pub(super) fn glow(&self, c: &Canvas, r: R, k: f32, much: f32) {
        if much <= 0.0 { return }
        if !self.s.reduced { for (d, a) in [(12.0, 0.05), (9.0, 0.07), (6.0, 0.10), (3.0, 0.16)] { c.line(r.grow(d), k + d, accent().a(a * much), 3.5) } }
        c.line(r, k, accent().a(much), 3.0);
    }
}
