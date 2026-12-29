//! Below the search's own finds: the same words in the shops of the launchers on this PC.
use super::{pages::PAD, *};
use crate::stores::{Answer, Offer, plain};
use std::time::Duration;

/// Typing has to rest for so long before the shops are asked.
pub const REST: Duration = Duration::from_millis(600);

#[derive(Default)]
pub struct Offers { seen: String, since: Option<Instant>, asked: String, waiting: Vec<Platform>, answers: Vec<Answer> }

impl Ui {
    /// The words to look for now, once for each search. `launchers` is only asked when there are some.
    pub fn shop_for(&mut self, launchers: impl Fn() -> Vec<Platform>) -> Option<(String, Vec<Platform>)> {
        if self.page != Page::Search { return None }
        let q = self.query.trim();
        if q != self.offers.seen { self.offers = Offers { seen: q.into(), since: Some(Instant::now()), ..Default::default() } }
        let o = &mut self.offers;
        if o.seen.chars().count() < 2 || o.asked == o.seen || o.since.is_some_and(|t| t.elapsed() < REST) { return None }
        o.asked = o.seen.clone();
        o.waiting = launchers();
        Some((o.asked.clone(), o.waiting.clone()))
    }

    pub fn offered(&mut self, a: Answer) {
        let o = &mut self.offers;
        if a.query != o.asked { return } // something else was typed meanwhile
        o.waiting.retain(|p| *p != a.platform);
        o.answers.push(a);
        o.answers.sort_by_key(|a| Platform::ALL.iter().position(|p| *p == a.platform));
    }

    /// Without what is installed already, whichever launcher it came from, and what the library shows above.
    fn new_offers(&self, a: &Answer) -> Vec<Offer> {
        let have = |o: &Offer| self.games.iter().any(|g| g.id == o.id || (g.installed && plain(&g.name) == plain(&o.name)));
        a.offers.iter().flatten().filter(|o| !have(o)).cloned().collect()
    }

    pub(super) fn offer(&self, id: &str) -> Option<&Offer> { self.offers.answers.iter().flat_map(|a| a.offers.iter().flatten()).find(|o| o.id == id) }

    /// `above` = the PC itself had something. Returns where the page ends.
    pub(super) fn offer_shelves(&mut self, c: &Canvas, r: R, mut y: f32, above: bool) -> f32 {
        let line = |c: &Canvas, y: f32, t: &str| c.text(t, R::new(r.x + PAD, y, r.w - 2.0 * PAD, 30.0), semibold(17), DIM, Align::Left);
        let answers: Vec<(Platform, Option<Vec<Offer>>)> = self.offers.answers.iter().map(|a| (a.platform, a.offers.as_ref().map(|_| self.new_offers(a)))).collect();
        let mut any = above;
        for (p, offers) in answers {
            match offers {
                None => { line(c, y, &format!("{} did not answer.", p.name())); y += 44.0; any = true }
                Some(v) if v.is_empty() => {}
                Some(v) => {
                    let sec = if p == Platform::Steam { 32 } else { 33 };
                    y = self.rack(c, r, y, sec, &format!("Get it on {}", p.name()), v.len(), &mut |ui, c, b, i| ui.offer_card(c, &v[i], b, sec)) + 26.0;
                    any = true;
                }
            }
        }
        if !self.offers.waiting.is_empty() {
            let names: Vec<_> = self.offers.waiting.iter().map(|p| p.name()).collect();
            line(c, y, &format!("Looking on {}…", names.join(" and ")));
            y += 44.0;
        } else if !any && self.offers.asked == self.query.trim() {
            line(c, y, &format!("Nothing found for “{}”", self.query.trim()));
            y += 44.0;
        }
        y
    }

    fn offer_card(&mut self, c: &Canvas, o: &Offer, r: R, sec: u32) {
        let l = self.hit(r, sec, Act::Offer(o.id.clone()));
        if r.x > self.clip.right() || r.right() < self.clip.x || r.y > self.clip.bottom() || r.bottom() < self.clip.y { return }
        let k = 10.0;
        let cover = R::new(r.x, r.y, r.w, r.h - 56.0);
        c.fade(cover, k, &[(0.0, raised()), (1.0, panel())], false);
        self.picture(c, &format!("{}#offer", o.id), &o.cover, cover, k, 1.0 + 0.04 * l.hot, 0.5);
        let b = R::new(cover.x + 10.0, cover.bottom() - 40.0, cover.w - 20.0, 30.0);
        c.fill(b, 7.0, if o.owned { rgb(0xf4f5f6) } else { bg().a(0.86) });
        c.text(&if o.owned { "Install".to_string() } else { format!("Open in {}", o.platform.name()) }, b, semibold(14), if o.owned { rgb(0x101113) } else { TEXT }, Align::Center);
        c.line(cover, k, WHITE.a(0.08 + 0.5 * l.hot), 1.0 + l.hot);
        self.ring(c, cover, k, &l);
        c.text(&o.name, R::new(r.x + 2.0, cover.bottom() + 8.0, r.w - 4.0, 24.0), semibold(16), TEXT, Align::Left);
        c.text(if o.owned { "In your library" } else { &o.price }, R::new(r.x + 2.0, cover.bottom() + 31.0, r.w - 4.0, 20.0), regular(14), DIM, Align::Left);
    }
}
