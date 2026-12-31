//! Showing and hiding: gaming mode, the desktop below it, and the guide.
use super::*;

impl Host {
    pub(super) fn command(&mut self, c: usize) {
        match c {
            0 => self.show(),
            1 => self.hide(),
            2 => if self.gaming && self.front { self.hide() } else { self.show() },
            3 => self.toggle_guide(),
            _ => self.quit = true,
        }
    }

    /// Gaming mode. Never over a running game: whoever asks is not the person playing it.
    pub(super) fn show(&mut self) {
        if !system::game_in_front() { self.appear() }
    }

    pub(super) fn appear(&mut self) {
        self.close_guide(false);
        if !self.gaming || self.asleep { self.fit() }
        self.gaming = true;
        self.status();
        self.asleep = false;
        self.ui.gaming = true;
        self.dirty = true;
        // drawn before it is shown: no empty window flashes
        let _ = self.paint();
        unsafe { let _ = ShowWindow(self.main, SW_SHOW); }
        fg::force(self.main.0.cast());
    }

    /// The traditional desktop is still there as it was left; this window only gets out of its way.
    pub(super) fn hide(&mut self) {
        self.close_guide(false);
        self.ui.close_popup();
        self.ui.dismiss_bar();
        self.stop_speed();
        if self.rest.rests() {
            // this window stays until there is something to see below it
            self.ui.say("Opening the desktop…");
            let _ = self.paint();
            self.rest.wake();
            rest::wait_for_desktop(Duration::from_secs(8));
            self.ui.note = None;
        }
        unsafe { let _ = ShowWindow(self.main, SW_HIDE); }
        (self.gaming, self.front, self.ui.gaming) = (false, false, false);
        self.release();
        self.save();
    }

    pub(super) fn fit(&mut self) {
        let r = screen(unsafe { MonitorFromWindow(self.main, MONITOR_DEFAULTTOPRIMARY) });
        unsafe { let _ = SetWindowPos(self.main, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
        self.ui.drop_pictures(); // each picture was made for the old size
        self.dirty = true;
    }

    // ---------- the guide ----------

    pub(super) fn toggle_guide(&mut self) {
        if self.guide_open { return self.close_guide(true) }
        let game = system::game_in_front();
        if game && !self.ui.s.guide_over_games { return }
        self.before = unsafe { GetForegroundWindow() }.0 as isize;
        (self.guide_open, self.ui.guide_open, self.dirty) = (true, true, true);
        self.over_game = game;
        self.ui.open_guide();
        self.hear(false);
        self.status(); // the sound devices
        (self.ui.clock, self.ui.windows) = (system::clock(), system::windows());
        self.pad.reset();
        self.place_guide();
        let _ = self.paint();
        unsafe { let _ = ShowWindow(self.guide, SW_SHOWNOACTIVATE); }
        // the game loses the focus, or it would hear the controller, the keys and the mouse as well. Our own window keeps it and
        // passes its keys on; losing it would also bring the other desktop's taskbar up over it.
        if !self.front { fg::force(self.guide.0.cast()) }
        if let Some(h) = &self.home { h.alone(true) }
    }

    /// At the left edge of the screen that is being used.
    pub(super) fn place_guide(&mut self) {
        unsafe {
            let r = screen(MonitorFromWindow(HWND(self.before as _), MONITOR_DEFAULTTOPRIMARY));
            let k = scale((r.right - r.left) as u32, (r.bottom - r.top) as u32, self.ui.s.scale);
            let (w, h) = guide_size(k);
            let _ = SetWindowPos(self.guide, Some(HWND_TOPMOST), r.left + (24.0 * k) as i32, r.top + (r.bottom - r.top - h as i32) / 2, w as i32, h as i32, SWP_NOACTIVATE);
        }
        self.dirty = true;
    }

    pub(super) fn close_guide(&mut self, back: bool) {
        if !self.guide_open { return }
        (self.guide_open, self.ui.guide_open) = (false, false);
        self.later.clear();
        if let Some(h) = &self.home { h.alone(false) }
        let ours = unsafe { GetForegroundWindow() } == self.guide;
        // before it is hidden: Windows would choose the next window itself. A game that went down to the taskbar comes up again
        if back && ours && self.before != 0 { system::show_window(self.before) }
        unsafe { let _ = ShowWindow(self.guide, SW_HIDE); }
        self.guide_surface = None;
        if !self.gaming { self.release() }
        self.pad.reset();
    }
}
