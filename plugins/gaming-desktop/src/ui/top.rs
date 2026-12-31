//! What floats over every page: the name, the tabs in their bar, and at the right notifications, controller, network, time
//! and the person.
use super::{popup::Popup, *};
use crate::{pad::Battery, system::Net};

pub(super) const SEC: u32 = 1;
/// Where pages begin.
pub(super) const TOP: f32 = 84.0;
const BAR_H: f32 = 60.0;
pub(super) const TABS: [(Page, char, &str); 5] = [(Page::Discover, '\u{e80f}', "Discover"), (Page::Library, '\u{e8f1}', "Library"), (Page::Apps, '\u{ecaa}', "Tools & Apps"), (Page::Search, '\u{e721}', "Search"), (Page::Settings, '\u{e713}', "Settings")];

impl Ui {
    /// The tab a page belongs to.
    pub(super) fn tab(&self) -> usize {
        match self.page {
            Page::Discover | Page::Boost | Page::Perf | Page::Platforms => 0,
            Page::Library | Page::Game(_) => 1,
            Page::Apps => 2,
            Page::Search => 3,
            Page::Settings | Page::Look | Page::Audio | Page::Weather | Page::Updates => 4,
        }
    }

    pub(super) fn top_bar(&mut self, c: &Canvas) {
        (self.lane, self.paged, self.clip) = (None, false, R::new(0.0, 0.0, self.width, self.height));
        let f = semibold(16);
        let on = self.tab();
        // the whole bar where it fits between the name and the clock, else only the open tab has its name
        let wide = |i: usize, short: bool| 22.0 + if short && i != on { 0.0 } else { 13.0 + c.g.text_width(TABS[i].2, f) } + 42.0;
        let total = |short: bool| (0..TABS.len()).map(|i| wide(i, short)).sum::<f32>() + 16.0 + 4.0 * 7.0;
        let short = self.width / 2.0 - total(false) / 2.0 < 300.0;
        let w = total(short);
        let bar = R::new((self.width - w) / 2.0, 12.0, w, BAR_H);
        self.dark_glass(c, bar, BAR_H / 2.0);
        let mut x = bar.x + 8.0;
        for (i, (page, icon, name)) in TABS.into_iter().enumerate() {
            let r = R::new(x, bar.y + 8.0, wide(i, short), BAR_H - 16.0);
            let l = self.hit(r, SEC, Act::Go(page));
            let k = r.h / 2.0;
            if i == on { c.fill(r, k, accent().a(0.13)); self.glow(c, r, k, 0.92) } else { c.fill(r, k, WHITE.a(0.10 * l.hot)) }
            let ink = TEXT.a(if i == on { 1.0 } else { 0.86 + 0.14 * l.hot });
            c.icon(icon, R::new(r.x + 21.0, r.y, 22.0, r.h), 19, ink);
            if !short || i == on { c.text(name, R::new(r.x + 56.0, r.y, r.w - 60.0, r.h), f, ink, Align::Left) }
            if l.focus { c.line(r.grow(4.0), k + 4.0, WHITE.a(0.35 + 0.65 * l.hot), 3.0) }
            x += r.w + 7.0;
        }

        c.icon('\u{e7fc}', R::new(64.0, 25.0, 30.0, 34.0), 25, TEXT);
        if bar.x > 270.0 {
            c.text("Gaming Desktop", R::new(104.0, 25.0, 150.0, 34.0), f, TEXT, Align::Left);
            c.dot(104.0 + c.g.text_width("Gaming Desktop", f) + 10.0, 43.0, 3.5, accent());
        }
        self.status(c, bar.right());
    }

    /// A round button of the right side; the one that is open or focused is lit.
    fn sign(&mut self, c: &Canvas, x: f32, act: Act, icon: char, ink: Color) -> R {
        let r = R::new(x - 19.0, 23.0, 38.0, 38.0);
        let l = self.hit(r, SEC, act);
        c.fill(r, 19.0, bg().a(0.28).to(WHITE.a(0.20), l.hot));
        c.icon(icon, r, 19, ink);
        self.ring(c, r, 19.0, &l);
        r
    }

    fn status(&mut self, c: &Canvas, left: f32) {
        let right = self.width - 29.0;
        let face = R::new(right - 42.0, 21.0, 42.0, 42.0);
        let l = self.hit(face, SEC, Act::Open(Popup::Me));
        c.fill(face, 21.0, accent().to(look::tint(), 0.45));
        c.text(&self.user.0.chars().next().unwrap_or('?').to_uppercase().to_string(), face, semibold(18), TEXT, Align::Center);
        let art = self.user.1.clone();
        if art != Art::default() { self.picture(c, "me#face", &art, face, 21.0, 1.0, 0.5); }
        c.line(face, 21.0, WHITE.a(0.20 + 0.5 * l.hot), 1.5);
        self.ring(c, face, 21.0, &l);

        let clock = c.g.text_width(&self.clock.0, f_clock()).max(c.g.text_width(&self.clock.1, regular(13))).ceil() + 2.0;
        let x = face.x - 14.0 - clock;
        c.text(&self.clock.0, R::new(x, 23.0, clock, 21.0), f_clock(), TEXT, Align::Right);
        c.text(&self.clock.1, R::new(x, 43.0, clock, 18.0), regular(13), TEXT.a(0.86), Align::Right);

        let icon = net_look(self.net).0;
        self.sign(c, x - 33.0, Act::Network, icon, TEXT);
        let pad = self.sign(c, x - 77.0, Act::Open(Popup::Pad), '\u{e7fc}', if self.controller { TEXT } else { WHITE.a(0.38) });
        if self.controller && let Some(Battery::Level(n)) = self.battery {
            for i in 0..3 { c.fill(R::new(pad.x + 9.5 + i as f32 * 7.0, pad.bottom() - 7.0, 5.0, 2.5), 1.5, if i < n { if n == 1 { rgb(0xf06a55) } else { accent() } } else { WHITE.a(0.25) }) }
        }
        let bell = self.sign(c, x - 121.0, Act::Open(Popup::Bell), '\u{ea8f}', TEXT);
        if self.unread { c.dot(bell.right() - 8.0, bell.y + 8.0, 4.0, accent()) }
        self.weather_sign(c, left, bell.x);
    }
}

fn f_clock() -> Font { semibold(16) }

pub(super) fn net_look(n: Net) -> (char, &'static str) {
    match n {
        Net::Cable => ('\u{e839}', "Connected by cable"),
        Net::Wifi(bars) => (['\u{e872}', '\u{e872}', '\u{e873}', '\u{e874}', '\u{e701}'][bars.min(4) as usize], "Connected by Wi-Fi"),
        Net::Limited => ('\u{e774}', "Connected, no internet"),
        Net::None => ('\u{f384}', "Not connected"),
    }
}
