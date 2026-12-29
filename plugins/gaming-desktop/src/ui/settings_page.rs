//! Settings, and what each switch does.
use super::{pages::PAD, *};

impl Ui {
    pub(super) fn settings(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Settings");
        let home = if self.home_button { "Opens the guide. Windows' Game Bar may open as well while another program is in front." } else { "This version of Windows does not give the button to programs. Use the shortcut below." };
        let open = || Err("Open".to_string());
        let go = Act::Go;
        let rows: [(Act, &str, &str, Result<bool, String>); 20] = [
            (go(Page::Look), "Customize", "Themes, accent color, background and layout.", open()),
            (Act::Set(1), "Taskbar", "Auto-hide: at the bottom edge, or Down at the end of a page. Always visible. Disabled: only the console.", Err(BARS[self.s.bar].into())),
            (Act::Set(12), "Performance panel", "Processor, graphics card and memory at the bottom left, except on Discover.", Ok(self.s.stats)),
            (Act::Set(13), "Button hints", "What the buttons do, at the bottom right, except on Discover.", Ok(self.s.hints)),
            (Act::Set(0), "Interface size", "Applied on top of the size your screen's resolution gives.", Err(format!("{:.0}%", self.s.scale * 100.0))),
            (Act::Set(2), "Animations", "Follows Windows as well: off there is off here.", Ok(self.s.animations)),
            (Act::Set(14), "Reduced effects", "No glass, glow or cross-fades, and smaller backgrounds. For slower PCs.", Ok(self.s.reduced)),
            (go(Page::Audio), "Audio", "Volume, microphone, and which device plays the sound.", open()),
            (Act::Set(4), "Xbox Home button", home, Ok(self.s.guide_button)),
            (Act::Set(5), "Guide shortcut", "Opens the guide from the keyboard, also over the traditional desktop.", Err(HOTKEYS[self.s.hotkey].0.into())),
            (Act::Set(6), "Guide over fullscreen games", "The game keeps the focus, so it hears the controller too. Off: the guide never appears over a game.", Ok(self.s.guide_over_games)),
            (Act::GameBar, "Windows Game Bar", "Choose in Windows whether the Home button opens the Game Bar too.", open()),
            (Act::ChooseBoost, "Gaming Mode", "Choose the services it pauses and the apps it closes.", open()),
            (Act::Set(3), "Download missing artwork", "Asks the game's own store for a cover this PC does not have. Kept on this PC.", Ok(self.s.download_art)),
            (Act::Scan, "Scan PC games", "Looks through every launcher again. F5 does the same.", Err(if self.scanning { "Scanning…" } else { "Scan" }.into())),
            (go(Page::Weather), "Weather", "The city and state whose weather is shown at the top right.", Err(self.s.place.as_ref().map_or("Set your city".into(), |p| p.name()))),
            (Act::Update(UpdateAct::Start), "Windows Update", "Looks for updates and installs what Windows recommends.", Err(self.updates.label())),
            (Act::Set(8), "Replace the Windows desktop", "Windows opens Gaming Desktop at sign-in instead of the desktop. \"Switch to desktop\" still works.", Ok(self.replaces)),
            (Act::Set(11), "Pause the desktop while gaming", "Frees about 45 MB. For WinRust's desktop, and only while Gaming Desktop replaces the Windows desktop.", Ok(self.s.rest_desktop)),
            (Act::Desktop, "Switch to desktop", "The normal Windows desktop. Start Gaming Desktop or use the shortcut to come back.", Err("Switch".into())),
        ];
        let mut y = y + 96.0;
        let w = (r.w - 2.0 * PAD).min(1250.0);
        for (act, name, text, value) in rows { self.setting(c, R::new(r.x + PAD, y, w, 74.0), 17, act, name, text, value); y += 82.0 }
        y
    }

    pub(super) fn set(&mut self, i: usize) -> Vec<Effect> {
        match i {
            0 => { let at = SCALES.iter().position(|s| (s - self.s.scale).abs() < 0.01).unwrap_or(2); self.s.scale = SCALES[(at + 1) % SCALES.len()] }
            1 => self.s.bar = (self.s.bar + 1) % BARS.len(),
            12 => self.s.stats ^= true,
            13 => self.s.hints ^= true,
            14 => { self.s.reduced ^= true; self.drop_pictures() }
            2 => self.s.animations ^= true,
            3 => { self.s.download_art ^= true; self.loader.online.store(self.s.download_art, std::sync::atomic::Ordering::Relaxed); self.drop_pictures() }
            4 => { self.s.guide_button ^= true; return vec![Effect::Save, Effect::HomeButton] }
            5 => { self.s.hotkey = (self.s.hotkey + 1) % HOTKEYS.len(); return vec![Effect::Save, Effect::Hotkey] }
            6 => self.s.guide_over_games ^= true,
            11 => self.s.rest_desktop ^= true,
            8 => return vec![Effect::Replace(!self.replaces)],
            _ => {}
        }
        vec![Effect::Save]
    }
}
