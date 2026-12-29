//! Carries out what the interface asks for, on threads of its own where that can take time.
use super::*;

impl Host {
    pub(super) fn carry_out(&mut self, effects: Vec<Effect>) {
        for e in effects {
            match e {
                Effect::Launch { id, name, what } => self.launch(id, name, what),
                Effect::Desktop => {
                    // from the guide over a game: the game goes down to the taskbar and keeps running
                    if self.guide_open && !self.front && system::game_in_front() { system::minimize(self.before) }
                    self.hide(); if self.ui.replaces { std::thread::spawn(shell::give_desktop); }
                }
                Effect::Replace(on) => {
                    let ok = shell::replace(on);
                    self.ui.replaces = shell::replaces();
                    self.ui.say(if !ok { "Windows did not accept the change." } else if on { "Gaming Desktop replaces the desktop from the next sign-in." } else { "The normal desktop is back from the next sign-in." });
                }
                // chosen in the guide by the person playing: that may leave the game, nothing else may
                Effect::Gaming => if self.guide_open { self.appear() } else { self.show() },
                Effect::CloseGuide => self.close_guide(true),
                Effect::Folder(d) => if !system::open_folder(&d) { self.ui.say("The folder could not be opened.") },
                Effect::Pick { game } => self.pick(game),
                Effect::PickPicture => self.pick_picture(),
                Effect::Scan => self.scan(),
                Effect::Save => self.save(),
                Effect::Hotkey => self.hotkey(),
                Effect::Window(h) => { self.close_guide(false); system::show_window(h) }
                Effect::Level { mic, to } => { system::set_volume(mic, to); self.hear(mic) }
                Effect::Mute { mic } => { system::toggle_mute(mic); self.hear(mic) }
                Effect::Device(id) => { if !system::use_device(&id) { self.ui.say("Windows could not switch to that device.") } self.status() }
                Effect::LookForUpdates => self.update(|_, tell| tell(updates::look())),
                Effect::InstallUpdates(ids) => { self.cancel.store(false, Relaxed); self.update(move |cancel, tell| updates::install(&ids, cancel, tell)) }
                Effect::CancelUpdates => self.cancel.store(true, Relaxed),
                Effect::Restart => { self.save(); if !updates::restart() { self.ui.say("Windows could not restart.") } }
                Effect::TurnOff => { self.save(); if !system::turn_off() { self.ui.say("Windows could not turn off the PC.") } }
                Effect::SignOut => { self.save(); if !system::sign_out() { self.ui.say("Windows could not sign out.") } }
                Effect::Sleep => { self.close_guide(true); self.save(); std::thread::spawn(system::sleep); }
                Effect::Lock => if !system::lock() { self.ui.say("Windows could not lock the PC.") },
                Effect::Speed(true) => {
                    let send = self.send.clone();
                    self.stop_speed = Arc::default();
                    let stop = self.stop_speed.clone();
                    std::thread::spawn(move || speed::run(&stop, &|m| { let _ = send.send(Result_::Speed(m)); wake(); }));
                }
                Effect::Boost(true) => {
                    let send = self.send.clone();
                    self.stop_boost = Arc::default();
                    let (stop, groups) = (self.stop_boost.clone(), self.ui.chosen_services());
                    std::thread::spawn(move || boost::run(&groups, &stop, &|m| { let _ = send.send(Result_::Boost(m)); wake(); }));
                }
                Effect::LookForChoices => self.look_for_choices(),
                Effect::Boost(false) => self.stop_boost.store(true, Relaxed),
                Effect::Speed(false) => self.stop_speed(),
                Effect::HomeButton => self.watch_home(),
            }
        }
    }

    /// Runs a part of Windows Update beside the window; what it tells comes back through `finished`.
    pub(super) fn update(&mut self, job: impl FnOnce(&AtomicBool, &dyn Fn(updates::Msg)) + Send + 'static) {
        let (send, cancel) = (self.send.clone(), self.cancel.clone());
        std::thread::spawn(move || job(&cancel, &|m| { let _ = send.send(Result_::Update(m)); wake(); }));
    }

    /// Asks each launcher's shop for what was typed; the answers come back through `finished`, the quicker one first.
    pub(super) fn shop(&mut self) {
        if let Some(q) = self.ui.city_due() {
            let send = self.send.clone();
            std::thread::spawn(move || { let found = weather::find(&q); let _ = send.send(Result_::Cities(q, found)); wake(); });
        }
        let Some((query, launchers)) = self.ui.shop_for(stores::launchers) else { return };
        self.dirty = true;
        for p in launchers {
            let (send, query) = (self.send.clone(), query.clone());
            std::thread::spawn(move || { let _ = send.send(Result_::Offers(stores::search(p, &query))); wake(); });
        }
    }

    pub(super) fn look_for_choices(&self) {
        let send = self.send.clone();
        std::thread::spawn(move || { let _ = send.send(Result_::Choices(Choices { apps: closer::running(), services: boost::running() })); wake(); });
    }

    /// Gaming Mode has its permission: now the picked apps go.
    pub(super) fn close_apps(&self) {
        let (send, picked) = (self.send.clone(), self.ui.s.close_apps.clone());
        if !picked.is_empty() { std::thread::spawn(move || { let _ = send.send(Result_::Closed(closer::close(&picked))); wake(); }); }
    }

    /// Nobody is looking any more, or a game wants the connection.
    pub(super) fn stop_speed(&self) { self.stop_speed.store(true, Relaxed) }

    pub(super) fn launch(&mut self, id: Option<String>, name: String, what: Launch) {
        self.stop_speed();
        self.close_guide(false);
        if let Some(id) = id {
            let t = now();
            if let Some(i) = self.ui.games.iter().position(|g| g.id == id) { let mut g = self.ui.games.remove(i); g.last_played = t; self.ui.games.insert(0, g) }
            self.ui.s.launched.insert(id, t);
            self.save();
        }
        self.ui.say(format!("Starting {name}…"));
        let send = self.send.clone();
        // a cold client or a Store app takes seconds to answer
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let _ = send.send(Result_::Started { name, ok: system::start(&what) });
            wake();
        });
    }

    pub(super) fn scan(&mut self) {
        if self.ui.scanning { return }
        self.ui.scanning = true;
        self.dirty = true;
        let (s, send) = (self.ui.s.clone(), self.send.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let games = library::scan(&s);
            let _ = send.send(Result_::Found(Found { games, apps: apps(&s), pins: system::pins(), launchers: library::launchers() }));
            wake();
        });
    }

    pub(super) fn finished(&mut self, r: Result_) {
        self.dirty = true;
        match r {
            Result_::Started { ok: true, .. } => {}
            Result_::Started { name, ok: false } => self.ui.say(format!("{name} did not start. Is its launcher still installed?")),
            Result_::Update(m) => { let e = self.ui.updates.heard(m); self.carry_out(e) }
            Result_::Perf(s) => self.ui.heard(s),
            Result_::Offers(a) => self.ui.offered(a),
            Result_::Weather(p, n) => self.ui.weather_came(&p, n),
            Result_::Cities(q, found) => self.ui.city_found(&q, found),
            Result_::Choices(c) => self.ui.found_choices(c),
            Result_::Closed(r) => { if let Some(t) = r.text() { self.ui.say(t) } self.look_for_choices() }
            Result_::Boost(m) => {
                match &m { boost::Msg::Working => self.close_apps(), boost::Msg::Off(Some(why)) => self.ui.say(format!("Gaming Mode is off. {why}.")), _ => {} }
                self.ui.boost.heard(m);
            }
            Result_::Speed(m) => self.ui.speed.heard(m),
            Result_::Status(s) => (self.ui.sound, self.ui.net) = (s.sound, s.net),
            Result_::Found(f) => {
                if self.ui.scanned { let n = f.games.iter().filter(|g| g.installed).count(); self.ui.say(format!("{n} installed game{} found", if n == 1 { "" } else { "s" })) }
                (self.ui.games, self.ui.apps, self.ui.pins, self.ui.scanning, self.ui.scanned) = (f.games, f.apps, f.pins, false, true);
                self.ui.launchers = f.launchers;
                self.ui.drives = system::drives();
            }
        }
    }

    pub(super) fn save(&mut self) { if let Err(e) = self.ui.s.save(&settings::file()) { self.ui.say(format!("The settings could not be saved: {e}")) } }

    pub(super) fn hotkey(&mut self) {
        let (name, mods, key) = HOTKEYS[self.ui.s.hotkey];
        unsafe {
            let _ = UnregisterHotKey(Some(self.main), 1);
            if key != 0 && RegisterHotKey(Some(self.main), 1, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, key).is_err() { self.ui.say(format!("{name} is used by another program. Choose another shortcut in Settings.")) }
        }
    }

    pub(super) fn watch_home(&mut self) {
        self.home = None;
        if self.ui.s.guide_button { self.home = Home::watch(self.main, HOME); self.ui.home_button = self.home.is_some() }
    }

    /// Windows' own file window. None: cancelled.
    pub(super) fn choose_file(&self, title: PCWSTR, kind: PCWSTR, files: PCWSTR) -> Option<String> {
        let choose = || -> windows::core::Result<String> {
            unsafe {
                let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                d.SetTitle(title)?;
                d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: kind, pszSpec: files }])?;
                d.SetOptions(d.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | windows::Win32::UI::Shell::FOS_NODEREFERENCELINKS)?;
                d.Show(Some(self.main))?;
                let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0.cast()));
                Ok(s)
            }
        };
        choose().ok()
    }

    pub(super) fn pick_picture(&mut self) {
        let Some(f) = self.choose_file(w!("Choose a background"), w!("Pictures"), w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp")) else { return };
        (self.ui.s.picture, self.ui.s.backdrop, self.dirty) = (Some(f), 1, true);
        self.save();
    }

    pub(super) fn pick(&mut self, game: bool) {
        let Some(path) = self.choose_file(if game { w!("Choose a game") } else { w!("Choose an app") }, w!("Programs and shortcuts"), w!("*.exe;*.lnk;*.url")) else { return };
        if self.ui.s.manual.iter().any(|m| m.game == game && m.path.eq_ignore_ascii_case(&path)) { return self.ui.say("It is already there.") }
        let m = Manual { name: std::path::Path::new(&path).file_stem().map_or(path.clone(), |s| s.to_string_lossy().into_owned()), path, game };
        self.ui.say(format!("{} was added", m.name));
        if game { self.ui.games.push(library::manual(&m)); self.ui.page = Page::Library } else { self.ui.apps.insert(0, AppRow { name: m.name.clone(), row: m.path.clone(), manual: true }) }
        self.ui.s.manual.push(m);
        self.save();
        self.dirty = true;
    }
}
