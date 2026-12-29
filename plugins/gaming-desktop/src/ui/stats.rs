//! The sidebar's tiles: processor, graphics card, memory and the internet speed test.
use super::*;
use crate::{perf::Sample, speed::{End, Msg, Reading, Stage}};
use std::{collections::VecDeque, time::Duration};

const SPAN: Duration = Duration::from_secs(120);
const HOT: f32 = 90.0;
const WARN: Color = rgb(0xe5684f);
const GAP: f32 = 8.0;
/// The heading above the tiles, and the speed tile: whole, and where the sidebar is short.
const HEAD: f32 = 28.0;
const SPEED: (f32, f32) = (132.0, 60.0);
/// Gaming Mode below it, likewise.
const BOOST: (f32, f32) = (58.0, 40.0);

#[derive(Default)]
pub struct Perf { samples: VecDeque<Sample> }

#[derive(Default)]
pub struct Speed { pub running: bool, stopping: bool, now: Option<Reading>, end: Option<End> }

impl Speed {
    /// Starts the test, or stops the running one.
    pub fn press(&mut self) -> Vec<Effect> {
        if self.stopping { return vec![] }
        if self.running { self.stopping = true; return vec![Effect::Speed(false)] }
        *self = Speed { running: true, ..Default::default() };
        vec![Effect::Speed(true)]
    }
    pub fn heard(&mut self, m: Msg) {
        match m {
            Msg::Now(r) => self.now = Some(r),
            Msg::End(e) => {
                (self.running, self.stopping) = (false, false);
                if e != End::Done { self.now = None } // half a test is no result
                self.end = Some(e);
            }
        }
    }
    fn text(&self) -> String {
        match (self.running, &self.end, &self.now) {
            (true, ..) if self.stopping => "Stopping…".into(),
            (true, _, Some(Reading { stage: Stage::Down, .. })) => "Measuring download…".into(),
            (true, _, Some(Reading { stage: Stage::Up, .. })) => "Measuring upload…".into(),
            (true, ..) => "Finding a server…".into(),
            (_, Some(End::Done), Some(r)) => format!("Speedtest.net, used {}", data(r.used)),
            (_, Some(End::Failed), _) => "Did not finish. Try again later.".into(),
            (_, Some(End::Missing), _) => "Speedtest is not installed.".into(),
            (_, Some(End::Stopped), _) => "Stopped.".into(),
            _ => "Speedtest.net, uses about 1 GB".into(),
        }
    }
}

fn percent(v: Option<f32>) -> String { v.map_or("—".into(), |v| format!("{v:.0}%")) }
fn gb(v: u64) -> String { let v = v as f64 / (1u64 << 30) as f64; if v < 10.0 { format!("{v:.1} GB") } else { format!("{v:.0} GB") } }
fn number(v: Option<f32>) -> String { v.map_or("—".into(), |v| if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") }) }
fn data(bytes: u64) -> String { if bytes < 1_000_000_000 { format!("{} MB", bytes / 1_000_000) } else { format!("{:.1} GB", bytes as f64 / 1e9) } }

struct Tile<'a> { name: &'a str, value: Option<f32>, side: String, hot: bool }

impl Ui {
    pub fn heard(&mut self, s: Sample) {
        self.perf.samples.push_back(s);
        while self.perf.samples.front().zip(self.perf.samples.back()).is_some_and(|(a, b)| b.at - a.at > SPAN) { self.perf.samples.pop_front(); }
    }

    /// Fills `r` from the top; what does not fit loses its graph first, then its second line.
    pub(super) fn stats(&mut self, c: &Canvas, r: R) {
        let height = |low: f32| ((r.h - HEAD - low - 3.0 * GAP) / 2.0).min(104.0);
        let (speed, boost) = if height(SPEED.0 + BOOST.0) >= 34.0 { (SPEED.0, BOOST.0) } else { (SPEED.1, BOOST.1) };
        let (h, w) = (height(speed + boost), (r.w - GAP) / 2.0);
        if h < 24.0 { return }
        c.text("Performance", R::new(r.x + 12.0, r.y, r.w - 24.0, 20.0), semibold(13), FAINT, Align::Left);
        let y = r.y + HEAD;
        let last = self.perf.samples.back();
        let gpu = last.and_then(|s| s.gpu.as_ref());
        let temp = gpu.and_then(|g| g.temp);
        let share = |used: u64, total: u64| (total > 0).then_some(used as f32 / total as f32 * 100.0);
        type Of = fn(&Sample) -> Option<f32>;
        let tiles: [(Tile, Of); 4] = [
            (Tile { name: "CPU", value: last.map(|s| s.cpu), side: String::new(), hot: false }, |s| Some(s.cpu / 100.0)),
            (Tile { name: "GPU", value: gpu.and_then(|g| g.load), side: temp.map_or(String::new(), |t| format!("{t:.0} °C")), hot: temp.is_some_and(|t| t >= HOT) }, |s| Some(s.gpu.as_ref()?.load? / 100.0)),
            (Tile { name: "RAM", value: last.and_then(|s| share(s.used, s.total)), side: last.map_or(String::new(), |s| gb(s.used)), hot: false }, |s| Some(s.used as f32 / s.total.max(1) as f32)),
            (Tile { name: "VRAM", value: gpu.and_then(|g| share(g.used, g.total)), side: gpu.map_or(String::new(), |g| gb(g.used)), hot: false }, |s| s.gpu.as_ref().map(|g| g.used as f32 / g.total.max(1) as f32)),
        ];
        for (i, (t, of)) in tiles.into_iter().enumerate() {
            self.tile(c, R::new(r.x + (i % 2) as f32 * (w + GAP), y + (i / 2) as f32 * (h + GAP), w, h), t, of);
        }
        self.speed_tile(c, R::new(r.x, y + 2.0 * (h + GAP), r.w, speed));
        self.boost_tile(c, R::new(r.x, y + 2.0 * (h + GAP) + speed + GAP, r.w, boost));
    }

    fn tile(&self, c: &Canvas, b: R, t: Tile, of: impl Fn(&Sample) -> Option<f32>) {
        c.fill(b, 10.0, PANEL);
        c.line(b, 10.0, EDGE, 1.0);
        let (x, w, value) = (b.x + 12.0, b.w - 24.0, percent(t.value));
        if b.h < 58.0 {
            c.text(t.name, R::new(x, b.y, w, b.h), semibold(13), DIM, Align::Left);
            c.text(&value, R::new(x, b.y, w, b.h), semibold(15), if t.hot { WARN } else { TEXT }, Align::Right);
            return;
        }
        c.text(t.name, R::new(x, b.y + 9.0, w, 18.0), semibold(13), DIM, Align::Left);
        c.text(&t.side, R::new(x + 30.0, b.y + 9.0, w - 30.0, 18.0), regular(13), if t.hot { WARN } else { DIM }, Align::Right);
        c.text(&value, R::new(x, b.y + 27.0, w, 28.0), bold(21), TEXT, Align::Left);
        if b.h < 92.0 { return }
        let p = R::new(x, b.y + 62.0, w, b.h - 62.0 - 12.0);
        c.fill(R::new(p.x, p.bottom(), p.w, 1.0), 0.0, WHITE.a(0.14));
        for l in self.lines(of) {
            let l: Vec<_> = l.into_iter().map(|(a, v)| (p.x + a.clamp(0.0, 1.0) * p.w, p.bottom() - v.clamp(0.0, 1.0) * p.h)).collect();
            c.plot(p, &l, ACCENT);
        }
    }

    /// The last two minutes from left to right, 0 to 1. Broken where nothing was measured.
    fn lines(&self, of: impl Fn(&Sample) -> Option<f32>) -> Vec<Vec<(f32, f32)>> {
        let Some(end) = self.perf.samples.back().map(|s| s.at) else { return vec![] };
        let (mut out, mut before): (Vec<Vec<_>>, Option<Instant>) = (vec![vec![]], None);
        for s in &self.perf.samples {
            if before.is_some_and(|b| s.at - b > Duration::from_secs(4)) { out.push(vec![]) }
            let Some(v) = of(s) else { continue };
            before = Some(s.at);
            out.last_mut().unwrap().push((1.0 - (end - s.at).as_secs_f32() / SPAN.as_secs_f32(), v));
        }
        out
    }

    /// The whole tile is the button.
    fn speed_tile(&mut self, c: &Canvas, b: R) {
        let l = self.hit(b, super::chrome::SEC, Act::Speed);
        c.fill(b, 10.0, PANEL.to(RAISED, l.hot));
        c.line(b, 10.0, EDGE, 1.0);
        let (s, x, w) = (&self.speed, b.x + 12.0, b.w - 24.0);
        let r = s.now.as_ref();
        let (down, up, ping) = (number(r.and_then(|r| r.down)), number(r.and_then(|r| r.up)), r.and_then(|r| r.ping).map_or("—".into(), |p| format!("{p:.0}")));
        c.text("Speed test", R::new(x, b.y + 9.0, w - 26.0, 20.0), semibold(14), TEXT, Align::Left);
        c.icon(if s.running { '\u{e71a}' } else { '\u{e768}' }, R::new(b.right() - 32.0, b.y + 9.0, 20.0, 20.0), 14, DIM.to(TEXT, l.hot));
        if b.h < SPEED.0 {
            let text = if r.is_some() { format!("{down} / {up} Mbps, {ping} ms") } else { s.text() };
            c.text(&text, R::new(x, b.y + 30.0, w, 18.0), regular(13), DIM, Align::Left);
        } else {
            let cell = w / 3.0;
            for (i, (name, value, unit)) in [("Download", &down, "Mbps"), ("Upload", &up, "Mbps"), ("Ping", &ping, "ms")].into_iter().enumerate() {
                let x = x + i as f32 * cell;
                c.text(name, R::new(x, b.y + 35.0, cell, 16.0), regular(12), DIM, Align::Left);
                c.text(value, R::new(x, b.y + 50.0, cell - 4.0, 26.0), bold(20), TEXT, Align::Left);
                c.text(unit, R::new(x, b.y + 75.0, cell, 16.0), regular(12), FAINT, Align::Left);
            }
            c.text(&s.text(), R::new(x, b.y + 100.0, w, 18.0), regular(13), DIM, Align::Left);
        }
        if s.running {
            let p = R::new(x, b.bottom() - 9.0, w, 3.0);
            c.fill(p, 1.5, WHITE.a(0.1));
            c.fill(R::new(p.x, p.y, (p.w * r.map_or(0.0, |r| r.part)).max(3.0), p.h), 1.5, ACCENT);
        }
        self.ring(c, b, 10.0, &l);
    }
}
