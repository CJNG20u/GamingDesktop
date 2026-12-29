//! Performance: load and memory over the last two minutes, the drives, and the speed test.
use super::{pages::PAD, *};

const SEC: u32 = 27;

impl Ui {
    pub(super) fn perf_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Performance");
        let (x, w, y, gap) = (r.x + PAD, r.w - 2.0 * PAD, y + 96.0, 18.0);
        let side = 460.0_f32.min(w * 0.34);
        let left = w - side - gap;
        let (tw, th) = ((left - gap) / 2.0, 236.0);
        for (i, t) in self.load_tiles().into_iter().enumerate() { self.tile(c, R::new(x + (i % 2) as f32 * (tw + gap), y + (i / 2) as f32 * (th + gap), tw, th), t) }
        let bottom = y + 2.0 * th + gap;
        let note = match self.perf.card() { Some(n) => format!("Graphics card: {n}"), None => "This PC's graphics card does not report its load. Gaming Desktop reads it from NVIDIA's driver.".into() };
        c.text(&note, R::new(x + 4.0, bottom + 12.0, left, 24.0), regular(15), DIM, Align::Left);

        let x = x + left + gap;
        self.speed_tile(c, R::new(x, y, side, 168.0), SEC);
        let drives = self.drives.len();
        let b = R::new(x, y + 168.0 + gap, side, 62.0 + drives as f32 * 60.0);
        c.fill(b, 14.0, panel());
        c.line(b, 14.0, EDGE, 1.0);
        c.text("Storage", R::new(b.x + 20.0, b.y + 14.0, 200.0, 26.0), semibold(17), TEXT, Align::Left);
        for (i, d) in self.drives.iter().enumerate() {
            let (y, used) = (b.y + 52.0 + i as f32 * 60.0, (d.total - d.free) as f32 / d.total.max(1) as f32);
            c.text(&d.name, R::new(b.x + 20.0, y, 100.0, 24.0), semibold(16), TEXT, Align::Left);
            c.text(&format!("{} free of {}", size_text(d.free), size_text(d.total)), R::new(b.x + 90.0, y, side - 110.0, 24.0), regular(15), DIM, Align::Right);
            let line = R::new(b.x + 20.0, y + 31.0, side - 40.0, 8.0);
            c.fill(line, 4.0, WHITE.a(0.1));
            c.fill(R { w: (line.w * used).max(8.0), ..line }, 4.0, if used > 0.9 { rgb(0xe5684f) } else { accent() });
        }
        self.button_at(c, x, b.bottom() + gap, SEC, Act::Boost, Some('\u{e945}'), if self.boost.on() { "Turn off Gaming Mode" } else { "Gaming Mode…" }, false);
        (bottom + 40.0).max(b.bottom() + gap + 48.0)
    }
}
