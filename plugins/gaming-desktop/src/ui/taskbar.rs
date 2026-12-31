//! The taskbar: a dock at the bottom, sized for the couch. All apps, search, the apps pinned to the Windows taskbar, the open
//! windows, network, volume, clock and power. The controller's View button jumps into it and out again.
use super::*;
use crate::system::Win;

pub(super) const SEC_BAR: u32 = 2;
/// The dock's height, one button, the clock, and the room at both ends.
const H: f32 = 56.0;
const CELL: f32 = 50.0;
const CLOCK: f32 = 86.0;
const EDGES: f32 = 8.0;

/// A button in the middle: a pinned app, its open window, or a window without a pin.
struct Item { act: Act, icon: String, title: String, open: bool }

impl Ui {
    /// Pins first, each followed by its own windows; then the other windows in Windows' order.
    fn bar_items(&self) -> Vec<Item> {
        let window = |w: &Win| Item { act: Act::Window(w.hwnd), icon: w.exe.clone(), title: w.title.clone(), open: true };
        let of = |w: &Win, p: &system::Pin| !p.exe.is_empty() && w.exe.eq_ignore_ascii_case(&p.exe);
        let mut out = vec![];
        for p in &self.pins {
            let before = out.len();
            out.extend(self.windows.iter().filter(|w| of(w, p)).map(window));
            if out.len() == before { out.push(Item { act: Act::Pin(p.row.clone()), icon: p.icon.clone(), title: p.name.clone(), open: false }) }
        }
        out.extend(self.windows.iter().filter(|w| !self.pins.iter().any(|p| of(w, p))).map(window));
        // two pins of one program would show its windows twice
        let mut seen = std::collections::HashSet::new();
        out.retain(|i| seen.insert(i.act.clone()));
        out
    }

    /// The controller's way in and out: from the page to the first app, and back to where it was.
    pub(super) fn jump_to_bar(&mut self) {
        if self.s.bar == 2 { return }
        if self.in_bar() { return self.leave_bar() }
        let bar = || self.view.hits.iter().filter(|h| h.sec == SEC_BAR);
        let to = bar().find(|h| matches!(h.act, Act::Pin(_) | Act::Window(_))).or_else(|| bar().next()).map(|h| (h.sec, h.act.clone()));
        self.left = std::mem::replace(&mut self.view.focus, to);
    }
    pub(super) fn leave_bar(&mut self) { (self.view.focus, self.called) = (self.left.take(), false) }
    /// The Windows key: brings the taskbar and sends it away again. Without a taskbar it is the apps button.
    pub fn windows_key(&mut self) {
        self.close_popup();
        if self.s.bar == 2 { return self.drawer() }
        if self.called { return self.leave_bar() }
        if !self.in_bar() { self.jump_to_bar() }
        (self.called, self.pad) = (true, true);
    }
    /// Sends away what the Windows key brought.
    pub fn dismiss_bar(&mut self) { if self.called { self.leave_bar() } }
    pub(super) fn in_bar(&self) -> bool { self.view.focus.as_ref().is_some_and(|f| f.0 == SEC_BAR) }

    /// The apps button: shows all apps, and pressed again Discover.
    pub(super) fn drawer(&mut self) {
        if self.page != Page::Apps { self.go(Page::Apps) } else if self.before.last() == Some(&Page::Discover) { self.back(); } else { self.go(Page::Discover) }
    }

    /// With auto-hide it stays away until the pointer or the focus comes to it.
    pub(super) fn taskbar(&mut self, c: &Canvas) {
        if self.s.bar == 2 {
            (self.bar, self.dock) = (0.0, R::default());
            if self.in_bar() { self.leave_bar() }
            return;
        }
        self.called &= self.in_bar(); // the focus went back to the page
        let wanted = self.s.bar == 1 || self.called || (!self.pad && self.mouse.0 >= 0.0 && self.mouse.1 > self.height - if self.bar > 0.5 { BAR } else { 10.0 }) || (self.pad && self.in_bar());
        self.bar = self.toward(self.bar, if wanted { 1.0 } else { 0.0 }, 14.0, 0.004);
        (self.lane, self.paged, self.clip) = (None, false, R::new(0.0, 0.0, self.width, self.height));
        let page = R::new(0.0, self.height - 116.0 * self.bar, self.width, 116.0);
        // the page fades out below the dock instead of showing through round it
        c.fade(page, 0.0, &[(0.0, bg().a(0.0)), (0.55, bg().a(0.45)), (1.0, bg().a(0.7))], false);

        let split = 17.0;
        let key = if self.padded() && self.controller { 46.0 } else { 0.0 };
        let items = self.bar_items();
        let fixed = key + 5.0 * CELL + 2.0 * split + CLOCK + 2.0 * EDGES;
        let n = items.len().min(((page.w - 60.0 - fixed) / CELL).max(0.0) as usize);
        let w = fixed + n as f32 * CELL - if n == 0 { split } else { 0.0 };
        let area = R::new(page.x + (page.w - w) / 2.0, self.height - (H + 14.0) * self.bar, w, H);
        self.dock = area;
        if self.bar <= 0.0 { self.dock = R::default() } else { self.glass_a(c, area, 20.0, 0.62) }
        let mut tip = None;
        let mut x = area.x + EDGES;
        let rule = |x: &mut f32| { c.fill(R::new(*x + 8.0, area.y + 17.0, 1.0, H - 34.0), 0.0, WHITE.a(0.14)); *x += split };

        if key > 0.0 {
            // the View button: two windows, one over the other
            let o = R::new(x + 6.0, area.y + (H - 30.0) / 2.0, 30.0, 30.0);
            c.fill(o, 15.0, WHITE.a(if self.in_bar() { 0.2 } else { 0.1 }));
            c.line(R::new(o.x + 8.0, o.y + 9.0, 9.5, 7.5), 2.0, TEXT, 1.5);
            c.line(R::new(o.x + 12.5, o.y + 13.5, 9.5, 7.5), 2.0, TEXT, 1.5);
            x += key;
        }
        let (r, hot) = self.cell(c, area, x, Act::Drawer, if self.page == Page::Apps { "Hide apps" } else { "All apps" }, self.page == Page::Apps, &mut tip);
        let (side, mid) = (7.5 + 1.0 * hot, (r.x + r.w / 2.0, r.y + r.h / 2.0));
        for (dx, dy) in [(-1.0, -1.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 0.0)] { c.fill(R::new(mid.0 + dx * side + if dx < 0.0 { -1.25 } else { 1.25 }, mid.1 + dy * side + if dy < 0.0 { -1.25 } else { 1.25 }, side, side), 2.5, TEXT) }
        x += CELL;
        let (r, _) = self.cell(c, area, x, Act::Search, "Search", self.page == Page::Search, &mut tip);
        c.icon('\u{e721}', r, 18, TEXT);
        x += CELL;
        if n > 0 { rule(&mut x) }
        for i in items.into_iter().take(n) {
            let (r, hot) = self.cell(c, area, x, i.act, &i.title, false, &mut tip);
            // one size is loaded and drawn larger under the focus: no second picture, no flicker
            let full = 32.0;
            let slot = R::new(r.x + (r.w - full) / 2.0, r.y + (r.h - full) / 2.0 - 1.0, full, full);
            let art = Art { icon: Some(i.icon.clone()), ..Default::default() };
            if let Some((b, _, a)) = self.bitmap(c, &i.icon, &art, slot) { c.image(&b, slot.grow(-3.0 + 2.0 * hot), 0.0, a, 1.0, 0.5) }
            if i.open { let w = 6.0 + 10.0 * hot; c.fill(R::new(r.x + (r.w - w) / 2.0, area.bottom() - 6.0, w, 3.0), 1.5, accent()) }
            x += CELL;
        }
        rule(&mut x);
        x = self.tray(c, area, x, &mut tip);
        c.text(&self.clock.0, R::new(x, area.y + 9.0, CLOCK - 6.0, 21.0), semibold(16), TEXT, Align::Right);
        c.text(&self.clock.1, R::new(x, area.y + 29.0, CLOCK - 6.0, 18.0), regular(13), DIM, Align::Right);
        let (r, _) = self.cell(c, area, x + CLOCK, Act::Power(PowerAct::Menu), "Power", false, &mut tip);
        c.icon('\u{e7e8}', r, 18, TEXT);
        if let Some((at, text)) = tip { self.tip(c, area, at, &text) }
    }

    fn tray(&mut self, c: &Canvas, area: R, x: f32, tip: &mut Option<(f32, String)>) -> f32 {
        let (icon, name) = top::net_look(self.net);
        let (r, _) = self.cell(c, area, x, Act::Network, name, false, tip);
        c.icon(icon, r, 18, TEXT);
        let (icon, name) = match (self.side(false).level, self.side(false).muted) {
            (None, _) => ('\u{e74f}', "No sound device".to_string()),
            (Some(v), true) => ('\u{e74f}', format!("Volume {v}% (muted)")),
            (Some(v), _) => (['\u{e992}', '\u{e993}', '\u{e994}', '\u{e995}'][if v == 0 { 0 } else { (v as usize - 1) / 34 + 1 }.min(3)], format!("Volume {v}%")),
        };
        let (r, _) = self.cell(c, area, x + CELL, Act::Go(Page::Audio), &name, self.page == Page::Audio, tip);
        c.icon(icon, r, 18, TEXT);
        x + 2.0 * CELL
    }

    /// The square of one button and how far it is lit; the one under the pointer or the focus also gives the label.
    #[allow(clippy::too_many_arguments)]
    fn cell(&mut self, c: &Canvas, area: R, x: f32, act: Act, name: &str, on: bool, tip: &mut Option<(f32, String)>) -> (R, f32) {
        let side = CELL - 6.0;
        let r = R::new(x + 3.0, area.y + (H - side) / 2.0, side, side);
        let l = self.hit(r, SEC_BAR, act);
        c.fill(r, 11.0, WHITE.a(if on { 0.12 } else { 0.0 } + 0.14 * l.hot));
        if l.focus { self.glow(c, r.grow(1.5), 12.5, 0.35 + 0.65 * l.hot) }
        if l.hot > 0.5 { *tip = Some((r.x + r.w / 2.0, name.to_string())) }
        (r, l.hot)
    }

    /// The label over a button; for the controller also what A and B do there.
    fn tip(&self, c: &Canvas, area: R, at: f32, text: &str) {
        let f = semibold(17);
        let keys: &[(&str, Color, &str)] = if self.padded() && self.controller { &[("A", rgb(0x5fc26a), if self.page == Page::Apps && self.view.focus == Some((SEC_BAR, Act::Drawer)) { "Hide" } else { "Open" }), ("B", rgb(0xe8635a), "Back")] } else { &[] };
        let name = c.g.text_width(text, f).min(460.0);
        let wide = |s: &str| 40.0 + c.g.text_width(s, regular(16)) + 4.0;
        let w = name + 36.0 + keys.iter().map(|k| wide(k.2) + 14.0).sum::<f32>();
        let r = R::new((at - w / 2.0).clamp(8.0, self.width - w - 8.0), area.y - 54.0, w, 44.0);
        self.glass_a(c, r, 14.0, 0.80);
        c.text(text, R::new(r.x + 18.0, r.y, name + 2.0, r.h), f, TEXT, Align::Left);
        let mut x = r.x + 18.0 + name + 14.0;
        for (k, color, what) in keys {
            c.dot(x + 14.0, r.y + 22.0, 12.0, *color);
            c.text(k, R::new(x, r.y, 28.0, r.h), bold(15), rgb(0x101113), Align::Center);
            c.text(what, R::new(x + 34.0, r.y, wide(what), r.h), regular(16), TEXT, Align::Left);
            x += wide(what) + 14.0;
        }
    }
}
