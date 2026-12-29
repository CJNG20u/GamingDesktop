//! The power menu: lock, restart or turn off. It lies over the page, and while it is open nothing below can be reached.
use super::*;

pub(super) const SEC: u32 = 60;
const TILE: f32 = 190.0;
const GAP: f32 = 18.0;
const EDGE_IN: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PowerAct { Menu, Lock, Restart, Off }

impl Ui {
    fn power_area(&self) -> R {
        let (w, h) = (3.0 * TILE + 2.0 * GAP + 2.0 * EDGE_IN, 316.0);
        R::new((self.width - w) / 2.0, (self.height - h) / 2.0, w, h)
    }

    pub(super) fn power_act(&mut self, a: PowerAct) -> Vec<Effect> {
        match a {
            PowerAct::Menu => {
                self.power = true;
                // the harmless one first: pressing A twice only locks
                self.under = self.view.focus.replace((SEC, Act::Power(PowerAct::Lock)));
                self.view.hover = None;
                vec![]
            }
            PowerAct::Lock => vec![Effect::Lock],
            PowerAct::Restart => vec![Effect::Restart],
            PowerAct::Off => vec![Effect::TurnOff],
        }
    }

    /// The controller is back where it was. False = the menu was not open.
    pub fn close_power(&mut self) -> bool {
        if !std::mem::take(&mut self.power) { return false }
        self.view.focus = self.under.take();
        self.view.hover = None;
        true
    }

    /// A click beside the menu closes it.
    pub(super) fn beside_power(&self, x: f32, y: f32) -> bool { self.power && !self.power_area().has(x, y) }

    pub(super) fn power_menu(&mut self, c: &Canvas) {
        if !self.power { return }
        self.view.hits.clear();
        let all = R::new(0.0, 0.0, self.width, self.height);
        (self.lane, self.paged, self.clip) = (None, false, all);
        c.fill(all, 0.0, rgb(0).a(0.62));
        let area = self.power_area();
        c.fill(area, 20.0, PANEL);
        c.line(area, 20.0, WHITE.a(0.12), 1.0);
        c.text("Power", R::new(area.x + EDGE_IN, area.y + 24.0, 300.0, 34.0), bold(24), TEXT, Align::Left);
        let hint = if self.pad && self.controller { "B to close" } else { "Esc to close" };
        c.text(hint, R::new(area.right() - EDGE_IN - 200.0, area.y + 24.0, 200.0, 34.0), regular(15), DIM, Align::Right);
        for (i, (a, icon, name)) in [(PowerAct::Lock, '\u{e72e}', "Lock"), (PowerAct::Restart, '\u{e777}', "Restart"), (PowerAct::Off, '\u{e7e8}', "Turn off")].into_iter().enumerate() {
            let r = R::new(area.x + EDGE_IN + i as f32 * (TILE + GAP), area.y + 84.0, TILE, 200.0);
            let l = self.hit(r, SEC, Act::Power(a));
            c.fill(r, 14.0, RAISED.to(rgb(0x363a41), l.hot));
            c.line(r, 14.0, EDGE, 1.0);
            c.icon(icon, R::new(r.x, r.y + 40.0, r.w, 64.0), 44, TEXT);
            c.text(name, R::new(r.x, r.y + 132.0, r.w, 30.0), semibold(19), TEXT, Align::Center);
            self.ring(c, r, 14.0, &l);
        }
    }
}
