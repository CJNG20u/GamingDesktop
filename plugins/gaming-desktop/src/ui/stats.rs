//! What the PC is doing: processor, graphics card, memory and the internet speed test.
use super::*;
use crate::{perf::Sample, speed::{End, Msg, Reading, Stage}};
use std::{collections::VecDeque, time::Duration};

const SPAN: Duration = Duration::from_secs(120);
const HOT: f32 = 90.0;
const WARN: Color = rgb(0xe5684f);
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

pub(super) fn percent(v: Option<f32>) -> String { v.map_or("—".into(), |v| format!("{v:.0}%")) }
fn gb(v: u64) -> String { let v = v as f64 / (1u64 << 30) as f64; if v < 10.0 { format!("{v:.1} GB") } else { format!("{v:.0} GB") } }
fn number(v: Option<f32>) -> String { v.map_or("—".into(), |v| if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") }) }
fn data(bytes: u64) -> String { if bytes < 1_000_000_000 { format!("{} MB", bytes / 1_000_000) } else { format!("{:.1} GB", bytes as f64 / 1e9) } }

pub(super) struct Tile { name: &'static str, value: Option<f32>, side: String, hot: bool, of: fn(&Sample) -> Option<f32> }

/// The last measurement in percent. None: this PC does not tell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Load { pub cpu: Option<f32>, pub gpu: Option<f32>, pub ram: Option<f32>, pub vram: Option<f32> }

impl Perf {
    pub(super) fn now(&self) -> Load {
        let Some(s) = self.samples.back() else { return Load::default() };
        let share = |used: u64, total: u64| (total > 0).then_some(used as f32 / total as f32 * 100.0);
        Load { cpu: Some(s.cpu), gpu: s.gpu.as_ref().and_then(|g| g.load), ram: share(s.used, s.total), vram: s.gpu.as_ref().and_then(|g| share(g.used, g.total)) }
    }
    pub(super) fn card(&self) -> Option<&str> { self.samples.back()?.gpu.as_ref().map(|g| g.name.as_str()) }
}

impl Ui {
    pub fn heard(&mut self, s: Sample) {
        self.perf.samples.push_back(s);
        while self.perf.samples.front().zip(self.perf.samples.back()).is_some_and(|(a, b)| b.at - a.at > SPAN) { self.perf.samples.pop_front(); }
    }

    pub(super) fn load_tiles(&self) -> [Tile; 4] {
        let last = self.perf.samples.back();
        let gpu = last.and_then(|s| s.gpu.as_ref());
        let temp = gpu.and_then(|g| g.temp);
        let now = self.perf.now();
        [
            Tile { name: "Processor", value: now.cpu, side: String::new(), hot: false, of: |s| Some(s.cpu / 100.0) },
            Tile { name: "Graphics card", value: now.gpu, side: temp.map_or(String::new(), |t| format!("{t:.0} °C")), hot: temp.is_some_and(|t| t >= HOT), of: |s| Some(s.gpu.as_ref()?.load? / 100.0) },
            Tile { name: "Memory", value: now.ram, side: last.map_or(String::new(), |s| format!("{} of {}", gb(s.used), gb(s.total))), hot: false, of: |s| Some(s.used as f32 / s.total.max(1) as f32) },
            Tile { name: "Video memory", value: now.vram, side: gpu.map_or(String::new(), |g| format!("{} of {}", gb(g.used), gb(g.total))), hot: false, of: |s| s.gpu.as_ref().map(|g| g.used as f32 / g.total.max(1) as f32) },
        ]
    }

    pub(super) fn tile(&self, c: &Canvas, b: R, t: Tile) {
        c.fill(b, 14.0, panel());
        c.line(b, 14.0, EDGE, 1.0);
        let (x, w) = (b.x + 22.0, b.w - 44.0);
        c.text(t.name, R::new(x, b.y + 16.0, w, 24.0), semibold(17), TEXT, Align::Left);
        c.text(&t.side, R::new(x + 100.0, b.y + 16.0, w - 100.0, 24.0), regular(15), if t.hot { WARN } else { DIM }, Align::Right);
        c.text(&percent(t.value), R::new(x, b.y + 44.0, w, 44.0), bold(34), TEXT, Align::Left);
        let p = R::new(x, b.y + 100.0, w, b.h - 100.0 - 20.0);
        c.fill(R::new(p.x, p.bottom(), p.w, 1.0), 0.0, WHITE.a(0.14));
        if t.value.is_none() { c.text(if self.perf.samples.is_empty() { "Measuring…" } else { "This PC does not report it" }, p, regular(15), DIM, Align::Center) }
        for l in self.lines(t.of) {
            let l: Vec<_> = l.into_iter().map(|(a, v)| (p.x + a.clamp(0.0, 1.0) * p.w, p.bottom() - v.clamp(0.0, 1.0) * p.h)).collect();
            c.plot(p, &l, accent());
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
    pub(super) fn speed_tile(&mut self, c: &Canvas, b: R, sec: u32) {
        let l = self.hit(b, sec, Act::Speed);
        c.fill(b, 14.0, panel().to(raised(), l.hot));
        c.line(b, 14.0, EDGE, 1.0);
        let (s, x, w) = (&self.speed, b.x + 20.0, b.w - 40.0);
        let r = s.now.as_ref();
        let (down, up, ping) = (number(r.and_then(|r| r.down)), number(r.and_then(|r| r.up)), r.and_then(|r| r.ping).map_or("—".into(), |p| format!("{p:.0}")));
        c.text("Speed test", R::new(x, b.y + 14.0, w - 30.0, 26.0), semibold(17), TEXT, Align::Left);
        c.icon(if s.running { '\u{e71a}' } else { '\u{e768}' }, R::new(b.right() - 44.0, b.y + 14.0, 26.0, 26.0), 17, DIM.to(TEXT, l.hot));
        let cell = w / 3.0;
        for (i, (name, value, unit)) in [("Download", &down, "Mbps"), ("Upload", &up, "Mbps"), ("Ping", &ping, "ms")].into_iter().enumerate() {
            let x = x + i as f32 * cell;
            c.text(name, R::new(x, b.y + 50.0, cell, 20.0), regular(14), DIM, Align::Left);
            c.text(value, R::new(x, b.y + 70.0, cell - 4.0, 34.0), bold(26), TEXT, Align::Left);
            c.text(unit, R::new(x, b.y + 103.0, cell, 18.0), regular(13), FAINT, Align::Left);
        }
        c.text(&s.text(), R::new(x, b.y + 130.0, w, 20.0), regular(14), DIM, Align::Left);
        if s.running {
            let p = R::new(x, b.bottom() - 11.0, w, 4.0);
            c.fill(p, 2.0, WHITE.a(0.1));
            c.fill(R::new(p.x, p.y, (p.w * r.map_or(0.0, |r| r.part)).max(4.0), p.h), 2.0, accent());
        }
        self.ring(c, b, 14.0, &l);
    }
}
