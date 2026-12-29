//! Time, date and weather in the top right corner of the pages, and the page where the city is chosen.
use super::{pages::PAD, *};
use super::offers::REST;
use crate::weather::{CREDIT, Now, Place};
use std::time::Duration;

const SEC: u32 = 26;
/// The weather is asked for again after this, or sooner when nobody answered. What is older than `OLD` is not shown.
const FRESH: Duration = Duration::from_secs(30 * 60);
const RETRY: Duration = Duration::from_secs(2 * 60);
const OLD: Duration = Duration::from_secs(3 * 3600);

#[derive(Default)]
pub struct Weather {
    now: Option<(Now, Instant)>,
    asked: Option<Instant>,
    failed: bool,
    /// The city search: what is typed, since when, what was asked for, and the answer (Some(None) = nobody answered).
    pub typed: String,
    seen: String,
    since: Option<Instant>,
    sought: String,
    found: Option<Option<Vec<Place>>>,
}

impl Ui {
    /// The place to ask the weather for now.
    pub fn weather_due(&mut self) -> Option<Place> {
        let p = self.s.place.clone()?;
        let w = &mut self.weather;
        if w.asked.is_some_and(|t| t.elapsed() < if w.failed { RETRY } else { FRESH }) { return None }
        w.asked = Some(Instant::now());
        Some(p)
    }

    pub fn weather_came(&mut self, p: &Place, n: Option<Now>) {
        if self.s.place.as_ref() != Some(p) { return } // another city was chosen meanwhile
        self.weather.failed = n.is_none();
        if let Some(n) = n { self.weather.now = Some((n, Instant::now())) }
    }

    /// The city to look for now, once typing rests.
    pub fn city_due(&mut self) -> Option<String> {
        if self.page != Page::Weather { return None }
        let w = &mut self.weather;
        let q = w.typed.trim();
        if q != w.seen { (w.seen, w.since, w.found) = (q.into(), Some(Instant::now()), None) }
        if w.seen.chars().count() < 2 || w.sought == w.seen || w.since.is_some_and(|t| t.elapsed() < REST) { return None }
        w.sought = w.seen.clone();
        Some(w.sought.clone())
    }

    pub fn city_found(&mut self, typed: &str, all: Option<Vec<Place>>) {
        if typed != self.weather.seen { return }
        if all.is_none() { self.weather.sought.clear(); self.weather.since = Some(Instant::now() + Duration::from_secs(5)) }
        self.weather.found = Some(all);
    }

    pub(super) fn pick_place(&mut self, i: usize) -> Vec<Effect> {
        let Some(p) = self.weather.found.iter().flatten().flatten().nth(i).cloned() else { return vec![] };
        self.say(format!("Weather for {}", p.name()));
        self.s.place = Some(p);
        self.weather = Weather::default();
        vec![Effect::Save]
    }

    pub(super) fn forget_place(&mut self) -> Vec<Effect> { self.s.place = None; self.weather = Weather::default(); vec![Effect::Save] }

    /// `left`: where the search box ends. What has no room there is left out.
    pub(super) fn corner(&mut self, c: &Canvas, r: R, y: f32, left: f32) {
        let right = r.right() - PAD;
        let clock = c.g.text_width(&self.clock.0, semibold(20)).max(c.g.text_width(&self.clock.1, regular(13))).ceil() + 2.0;
        if right - clock < left + 8.0 { return }
        c.text(&self.clock.0, R::new(right - clock, y + 2.0, clock, 24.0), semibold(20), TEXT, Align::Right);
        c.text(&self.clock.1, R::new(right - clock, y + 27.0, clock, 18.0), regular(13), DIM, Align::Right);

        let now = self.weather.now.filter(|n| n.1.elapsed() < OLD).map(|n| n.0);
        let (icon, main, city) = match (&self.s.place, now) {
            (None, _) => ('\u{e753}', "Weather".into(), "Set your city".to_string()),
            (Some(p), Some(n)) => (n.look().0, format!("{} {}", n.degrees(self.s.fahrenheit), n.look().1), format!("{} · Open-Meteo", p.city)),
            (Some(p), None) => ('\u{e753}', if self.weather.failed { "No weather" } else { "…" }.into(), p.city.clone()),
        };
        let room = right - clock - 14.0 - left - 12.0;
        if room < 120.0 { return }
        let w = (c.g.text_width(&main, semibold(16)).max(c.g.text_width(&city, regular(13))).ceil() + 60.0).min(room);
        let b = R::new(right - clock - 14.0 - w, y, w, 46.0);
        let l = self.hit(b, 10, Act::Go(Page::Weather));
        c.fill(b, 12.0, WHITE.a(0.09 * l.hot));
        let sign = R::new(b.x + 8.0, b.y, 30.0, b.h);
        // the icon font has no snowflake
        if icon == '\u{2744}' { c.text("\u{2744}\u{fe0e}", sign, regular(22), TEXT, Align::Center) } else { c.icon(icon, sign, 22, TEXT) }
        c.text(&main, R::new(b.x + 46.0, b.y + 3.0, w - 54.0, 22.0), semibold(16), TEXT, Align::Left);
        c.text(&city, R::new(b.x + 46.0, b.y + 25.0, w - 54.0, 18.0), regular(13), DIM, Align::Left);
        self.ring(c, b, 12.0, &l);
    }

    pub(super) fn weather_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Weather");
        let (x, w) = (r.x + PAD, (r.w - 2.0 * PAD).min(900.0));
        let mut y = y + 100.0;
        if let Some(p) = self.s.place.clone() {
            self.weather_row(c, R::new(x, y, w, 62.0), Act::ForgetPlace, &p.name(), &p.country, "Remove");
            y += 70.0;
        }
        self.weather_row(c, R::new(x, y, w, 62.0), Act::Degrees, "Temperature", "Press to change", if self.s.fahrenheit { "Fahrenheit" } else { "Celsius" });
        y += 86.0;
        c.text(if self.s.place.is_some() { "Change the city" } else { "Set your city" }, R::new(x + 4.0, y, w, 28.0), semibold(20), TEXT, Align::Left);
        y += 40.0;
        let b = R::new(x, y, w, 58.0);
        c.fill(b, 14.0, PANEL);
        c.line(b, 14.0, WHITE.a(0.3), 1.5);
        c.icon('\u{e707}', R::new(b.x + 20.0, b.y, 22.0, b.h), 19, TEXT);
        let q = self.weather.typed.clone();
        let text = R::new(b.x + 58.0, b.y, b.w - 80.0, b.h);
        if q.is_empty() { c.text("Type a city and state, such as Miami, FL", text, regular(19), DIM, Align::Left) } else { c.text(&q, text, regular(19), TEXT, Align::Left) }
        c.fill(R::new(text.x + c.g.text_width(&q, regular(19)).min(text.w) + 1.0, b.y + 16.0, 2.0, b.h - 32.0), 0.0, ACCENT);
        y = b.bottom() + 16.0;
        if self.pad && self.controller { y = self.keyboard(c, x, y) + 16.0 }
        let found = self.weather.found.clone();
        let note = match &found {
            Some(None) => "The weather service does not answer. It is asked again in a moment.",
            Some(Some(f)) if f.is_empty() => "No city of that name was found.",
            None if q.trim().chars().count() > 1 => "Looking…",
            _ => "",
        };
        if !note.is_empty() { c.text(note, R::new(x + 4.0, y, w, 24.0), regular(15), DIM, Align::Left); y += 34.0 }
        for (i, p) in found.iter().flatten().flatten().enumerate() {
            self.weather_row(c, R::new(x, y, w, 62.0), Act::PickPlace(i), &p.name(), &p.country, "Choose");
            y += 70.0;
        }
        self.button_at(c, x, y + 8.0, SEC, Act::WeatherCredit, Some('\u{e8a7}'), "Weather data by Open-Meteo.com", false);
        c.text("Only the city is sent to the service. Licence of the data: CC BY 4.0.", R::new(x + 4.0, y + 64.0, w, 22.0), regular(14), DIM, Align::Left);
        y + 90.0
    }

    fn weather_row(&mut self, c: &Canvas, b: R, act: Act, name: &str, about: &str, value: &str) {
        let l = self.hit(b, SEC, act);
        c.fill(b, 12.0, PANEL.to(RAISED, l.hot));
        c.line(b, 12.0, EDGE, 1.0);
        c.text(name, R::new(b.x + 20.0, b.y + 9.0, b.w - 200.0, 22.0), semibold(16), TEXT, Align::Left);
        c.text(about, R::new(b.x + 20.0, b.y + 32.0, b.w - 200.0, 20.0), regular(13), DIM, Align::Left);
        c.text(value, R::new(b.right() - 170.0, b.y, 150.0, b.h), semibold(15), TEXT, Align::Right);
        self.ring(c, b, 12.0, &l);
    }
}

pub(super) fn credit() -> Vec<Effect> { vec![Effect::Launch { id: None, name: "Open-Meteo".into(), what: Launch::Open(CREDIT.into()) }] }
