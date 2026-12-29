//! One frame of either window.
use super::*;

impl Host {
    pub(super) fn size(&self) -> (u32, u32) { let mut r = RECT::default(); unsafe { let _ = GetClientRect(self.main, &mut r); } (r.right.max(1) as u32, r.bottom.max(1) as u32) }
    pub(super) fn scale(&self, guide: bool) -> f32 {
        if !guide { let (w, h) = self.size(); return scale(w, h, self.ui.s.scale) }
        let r = screen(unsafe { MonitorFromWindow(self.guide, MONITOR_DEFAULTTONEAREST) });
        scale((r.right - r.left) as u32, (r.bottom - r.top) as u32, self.ui.s.scale)
    }

    pub(super) fn paint(&mut self) -> windows::core::Result<()> {
        if !self.dirty && !self.ui.moving() { return Ok(()) }
        self.dirty = false;
        if let Err(e) = self.paint_once() {
            // the driver was updated or reset: once more with a new device, then it is a real error
            if self.gfx.alive() && e.code() != D2DERR_RECREATE_TARGET { return Err(e) }
            self.ui.drop_pictures();
            (self.surface, self.guide_surface) = (None, None);
            self.gfx = Gfx::new()?;
            self.dirty = true;
        }
        Ok(())
    }

    pub(super) fn paint_once(&mut self) -> windows::core::Result<()> {
        if self.guide_open {
            let k = self.scale(true);
            let (w, h) = guide_size(k);
            if self.guide_surface.is_none() { self.guide_surface = Some(Surface::floating(&self.gfx, self.guide, w, h).or_else(|_| Surface::window(&self.gfx, self.guide, w, h))?) }
            let s = self.guide_surface.as_mut().unwrap();
            s.resize(w, h)?;
            s.frame(&self.gfx, k, |c| self.ui.draw_guide(c))?;
            if !self.gaming || self.asleep { return Ok(()) }
            // two windows, one state: what still moves in either keeps the frames coming
            let moving = self.ui.moving();
            self.paint_main()?;
            if moving { self.dirty = true }
            return Ok(());
        }
        self.paint_main()
    }

    pub(super) fn paint_main(&mut self) -> windows::core::Result<()> {
        let ((w, h), k) = (self.size(), self.scale(false));
        if self.surface.is_none() { self.surface = Some(Surface::window(&self.gfx, self.main, w, h)?) }
        let s = self.surface.as_mut().unwrap();
        s.resize(w, h)?;
        s.frame(&self.gfx, k, |c| self.ui.draw(c, w as f32 / k, h as f32 / k))
    }
}
