//! The Audio page: volume, mute and device, for what is heard and for the microphone.
use super::{pages::PAD, *};
use crate::system::Sound;

const SEC: u32 = 22;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SoundAct { Level { mic: bool }, Mute { mic: bool }, Device(String) }

/// The line of a slider inside its row.
fn track(r: R) -> R { R::new(r.x + 62.0, r.y + 50.0, r.w - 62.0 - 90.0, 8.0) }
fn level_at(r: R, x: f32) -> i32 { let t = track(r); ((x - t.x) / t.w * 100.0).round().clamp(0.0, 100.0) as i32 }

impl Ui {
    pub fn side(&self, mic: bool) -> &Sound { &self.sound[mic as usize] }

    pub(super) fn sound_act(&mut self, a: SoundAct) -> Vec<Effect> {
        match a {
            // A on a slider: left and right turn it
            SoundAct::Level { mic } | SoundAct::Mute { mic } => vec![Effect::Mute { mic }],
            SoundAct::Device(id) => if self.sound.iter().flat_map(|s| &s.devices).any(|d| d.id == id && !d.default) { vec![Effect::Device(id)] } else { vec![] },
        }
    }

    /// `by` more or less than now.
    pub fn turn(&self, mic: bool, by: i32) -> Vec<Effect> { self.side(mic).level.map(|v| Effect::Level { mic, to: (v + by).clamp(0, 100) }).into_iter().collect() }

    /// The button went down here: true when it is on a slider, which then follows the pointer until `drop_slider`.
    pub fn grab(&mut self, x: f32, y: f32) -> bool {
        self.point(x, y, false);
        self.held = match &self.view.hover { Some((SEC, Act::Sound(SoundAct::Level { mic }))) => Some(*mic), _ => None };
        self.held.is_some()
    }
    pub fn drag(&self, x: f32) -> Vec<Effect> {
        let Some(mic) = self.held else { return vec![] };
        let row = self.view.hits.iter().find(|h| h.act == Act::Sound(SoundAct::Level { mic }));
        row.map(|h| level_at(h.r, x)).filter(|v| self.side(mic).level.is_some_and(|l| l != *v)).map(|to| Effect::Level { mic, to }).into_iter().collect()
    }
    pub fn drop_slider(&mut self) -> bool { self.held.take().is_some() }

    /// The slider under the pointer, or the taskbar's speaker: the wheel turns it.
    pub fn slider_under(&self) -> Option<bool> {
        match self.view.hover.as_ref()? {
            (taskbar::SEC_BAR, Act::Go(Page::Audio)) => Some(false),
            (_, Act::Sound(SoundAct::Level { mic })) => Some(*mic),
            _ => None,
        }
    }

    pub(super) fn audio_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Audio");
        let (x, gap) = (r.x + PAD, 20.0);
        let w = ((r.w - 2.0 * PAD - gap) / 2.0).min(760.0);
        let y = y + 100.0;
        let a = self.sound_side(c, R::new(x, y, w, 0.0), false);
        let b = self.sound_side(c, R::new(x + w + gap, y, w, 0.0), true);
        let y = a.max(b) + 18.0;
        self.button_at(c, x, y, SEC, Act::SoundSettings, Some('\u{e8a7}'), "More sound settings", false);
        y + 48.0
    }

    fn sound_side(&mut self, c: &Canvas, r: R, mic: bool) -> f32 {
        let s = self.side(mic).clone();
        let (title, text) = if mic { ("Microphone", "What others hear: games, apps and calls.") } else { ("Speakers and headphones", "What you hear: games, apps and calls.") };
        c.text(title, R::new(r.x + 4.0, r.y, r.w, 28.0), semibold(20), TEXT, Align::Left);
        c.text(text, R::new(r.x + 4.0, r.y + 28.0, r.w, 22.0), regular(14), DIM, Align::Left);
        let mut y = r.y + 64.0;
        let Some(level) = s.level else {
            let b = R::new(r.x, y, r.w, 76.0);
            c.fill(b, 12.0, panel());
            c.line(b, 12.0, EDGE, 1.0);
            c.text(if mic { "No microphone connected" } else { "No speakers or headphones connected" }, R::new(b.x + 22.0, b.y, b.w - 44.0, b.h), regular(16), DIM, Align::Left);
            return b.bottom() + 10.0;
        };

        let b = R::new(r.x, y, r.w, 84.0);
        self.sound_row(c, b, SoundAct::Level { mic });
        let icon = match (mic, s.muted) { (true, false) => '\u{e720}', (true, true) => '\u{f781}', (false, false) => '\u{e995}', (false, true) => '\u{e74f}' };
        c.icon(icon, R::new(b.x + 20.0, b.y + 40.0, 28.0, 28.0), 20, if s.muted { FAINT } else { TEXT });
        c.text("Volume", R::new(b.x + 62.0, b.y + 14.0, 200.0, 24.0), semibold(16), TEXT, Align::Left);
        let t = track(b);
        let at = t.w * level as f32 / 100.0;
        c.fill(t, 4.0, WHITE.a(0.12));
        if level > 0 { c.fill(R { w: at.max(8.0), ..t }, 4.0, if s.muted { FAINT } else { accent() }) }
        c.dot(t.x + at, t.y + 4.0, 9.0, WHITE);
        c.text(&format!("{level}%"), R::new(b.right() - 82.0, b.y + 41.0, 60.0, 26.0), semibold(16), TEXT, Align::Right);
        y += 94.0;

        let b = R::new(r.x, y, r.w, 60.0);
        self.sound_row(c, b, SoundAct::Mute { mic });
        c.text(if mic { "Mute microphone" } else { "Mute all sound" }, R::new(b.x + 22.0, b.y, b.w - 100.0, b.h), semibold(16), TEXT, Align::Left);
        self.switch(c, b.right() - 62.0, b.y + 20.0, s.muted);
        y += 78.0;

        c.text(if mic { "Record with" } else { "Play sound on" }, R::new(r.x + 4.0, y, r.w, 22.0), semibold(14), DIM, Align::Left);
        y += 30.0;
        for d in &s.devices {
            let b = R::new(r.x, y, r.w, 60.0);
            self.sound_row(c, b, SoundAct::Device(d.id.clone()));
            let mark = (b.x + 33.0, b.y + 30.0);
            c.dot(mark.0, mark.1, 11.0, if d.default { accent() } else { WHITE.a(0.3) });
            c.dot(mark.0, mark.1, if d.default { 5.0 } else { 9.5 }, if d.default { WHITE } else { panel() });
            c.text(&d.name, R::new(b.x + 62.0, b.y, b.w - 80.0, b.h), semibold(16), TEXT, Align::Left);
            y += 68.0;
        }
        y
    }

    fn sound_row(&mut self, c: &Canvas, b: R, a: SoundAct) {
        let l = self.hit(b, SEC, Act::Sound(a));
        c.fill(b, 12.0, panel().to(raised(), l.hot));
        c.line(b, 12.0, EDGE, 1.0);
        self.ring(c, b, 12.0, &l);
    }
}
