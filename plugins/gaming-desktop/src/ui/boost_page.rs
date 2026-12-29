//! What Gaming Mode does is chosen here before it goes on: the services it pauses (all, until told otherwise) and the apps it
//! closes (none, until told otherwise). The choice is kept.
use super::{pages::PAD, *};
use crate::{boost::GROUPS, closer::{APPS, Running}};

const SEC: u32 = 24;
const ROW: f32 = 62.0;

/// What runs now that could be chosen: apps, and places in `GROUPS`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices { pub apps: Vec<Running>, pub services: Vec<usize> }

fn flip(all: &mut Vec<String>, name: &str) { if all.iter().any(|a| a == name) { all.retain(|a| a != name) } else { all.push(name.into()) } }

impl Ui {
    /// The switch on Discover: off at once, but on only by way of the page.
    pub(super) fn boost_switch(&mut self) -> Vec<Effect> { if self.boost.off() { self.choose_boost() } else { self.boost.press() } }

    pub(super) fn choose_boost(&mut self) -> Vec<Effect> {
        self.go(Page::Boost);
        // A once more starts it with the last choice
        if self.pad { self.view.focus = Some((SEC, Act::StartBoost)) }
        vec![Effect::LookForChoices]
    }

    pub(super) fn pick_app(&mut self, name: &str) -> Vec<Effect> { flip(&mut self.s.close_apps, name); vec![Effect::Save] }
    pub(super) fn pick_service(&mut self, i: usize) -> Vec<Effect> { flip(&mut self.s.keep_services, GROUPS[i].0); vec![Effect::Save] }

    /// The places in `GROUPS` that are to be paused.
    pub fn chosen_services(&self) -> Vec<usize> { (0..GROUPS.len()).filter(|i| self.pauses(*i)).collect() }
    fn pauses(&self, i: usize) -> bool { !self.s.keep_services.iter().any(|k| k == GROUPS[i].0) }

    pub fn found_choices(&mut self, new: Choices) {
        // paused services do not run, but stay on the page
        let services = match &self.choices { Some(old) if !self.boost.off() => old.services.clone(), _ => new.services };
        self.choices = Some(Choices { services, ..new });
    }

    pub(super) fn boost_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Gaming Mode");
        let (x, gap) = (r.x + PAD, 20.0);
        let w = ((r.w - 2.0 * PAD - gap) / 2.0).min(760.0);
        let y = y + 100.0;
        let (icon, label) = self.boost.button();
        let after = self.button_at(c, x, y, SEC, Act::StartBoost, Some(icon), &label, true);
        let hint = if self.boost.off() { "Choose what to stop, then start. Your choice is kept for next time." } else { "Changes here count the next time you start it." };
        c.text(hint, R::new(after + 8.0, y, r.right() - PAD - after - 8.0, 48.0), regular(15), DIM, Align::Left);
        let y = y + 76.0;
        let found = self.choices.clone();
        let services: Vec<_> = found.iter().flat_map(|f| &f.services).map(|&i| (Act::PickService(i), GROUPS[i].0, GROUPS[i].1.to_string(), self.pauses(i))).collect();
        let picked = |n: &str| self.s.close_apps.iter().any(|a| a == n);
        let memory = |n: &str| found.iter().flat_map(|f| &f.apps).find(|r| r.name == n).map(|r| r.memory);
        let mut apps: Vec<_> = APPS.iter().map(|a| (a.0, memory(a.0), picked(a.0))).filter(|a| a.1.is_some() || a.2).collect();
        apps.sort_by_key(|a| std::cmp::Reverse(a.1)); // what frees most comes first
        let apps = apps.into_iter().map(|(n, m, on)| (Act::PickApp(n), n, m.map_or("Not running".into(), |m| format!("Uses {} MB", (m >> 20).max(1))), on)).collect();
        let a = self.choice_column(c, R::new(x, y, w, 0.0), ("Pause services", "They start again when Gaming Mode ends.", "Nothing to pause is running."), services);
        let b = self.choice_column(c, R::new(x + w + gap, y, w, 0.0), ("Close apps", "They stay closed. One with sound or unsaved work is left open.", "No app it knows is running."), apps);
        a.max(b)
    }

    fn choice_column(&mut self, c: &Canvas, r: R, (title, text, none): (&str, &str, &str), rows: Vec<(Act, &'static str, String, bool)>) -> f32 {
        c.text(title, R::new(r.x + 4.0, r.y, r.w, 28.0), semibold(20), TEXT, Align::Left);
        c.text(text, R::new(r.x + 4.0, r.y + 28.0, r.w, 22.0), regular(14), DIM, Align::Left);
        let mut y = r.y + 62.0;
        if rows.is_empty() { c.text(if self.choices.is_some() { none } else { "Looking…" }, R::new(r.x + 4.0, y, r.w, 24.0), regular(15), DIM, Align::Left) }
        for (act, name, about, on) in rows {
            let b = R::new(r.x, y, r.w, ROW);
            let l = self.hit(b, SEC, act);
            c.fill(b, 12.0, panel().to(raised(), l.hot));
            c.line(b, 12.0, EDGE, 1.0);
            c.text(name, R::new(b.x + 20.0, b.y + 9.0, b.w - 100.0, 22.0), semibold(16), TEXT, Align::Left);
            c.text(&about, R::new(b.x + 20.0, b.y + 32.0, b.w - 100.0, 20.0), regular(13), DIM, Align::Left);
            self.switch(c, b.right() - 58.0, b.y + 21.0, on);
            self.ring(c, b, 12.0, &l);
            y += ROW + 8.0;
        }
        y + 24.0
    }
}
