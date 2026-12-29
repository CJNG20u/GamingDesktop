//! The pages: Discover, Library, Tools & Apps, Search, Settings and one game.
use super::*;

pub(super) const PAD: f32 = 36.0;
const CARD: (f32, f32) = (188.0, 338.0);
const GAP: f32 = 20.0;

impl Ui {
    pub(super) fn page(&mut self, c: &Canvas, r: R) {
        self.clip = r;
        self.lane = None;
        let slide = 22.0 * (1.0 - self.enter);
        let top = -self.scroll.at + slide;
        self.paged = true;
        let page = self.page.clone();
        // opened and closed by hand: a closure would hold self while the page changes it
        c.open(r);
        let bottom = match &page {
            Page::Discover => self.discover(c, r, top),
            Page::Library => self.library(c, r, top),
            Page::Apps => self.apps_page(c, r, top),
            Page::Search => self.search(c, r, top),
            Page::Updates => self.updates_page(c, r, top),
            Page::Settings => self.settings(c, r, top),
            Page::Audio => self.audio_page(c, r, top),
            Page::Weather => self.weather_page(c, r, top),
            Page::Boost => self.boost_page(c, r, top),
            Page::Game(id) => self.details(c, r, top, id),
        };
        c.close();
        self.scroll.max = (bottom - top + BAR + 20.0 - r.h).max(0.0);
        if self.scroll.to > self.scroll.max { self.scroll.to = self.scroll.max; self.busy.set(true) }
        if self.enter < 1.0 { c.fill(r, 0.0, BG.a(1.0 - self.enter)) }
    }

    pub(super) fn head(&mut self, c: &Canvas, r: R, y: f32, title: &str) {
        if !title.is_empty() { c.text(title, R::new(r.x + PAD, y + 26.0, 500.0, 48.0), bold(30), TEXT, Align::Left) }
        let w = 520.0;
        let b = R::new(r.x + (r.w - w) / 2.0, y + 28.0, w, 46.0); // over the middle of the taskbar
        let l = self.hit(b, 10, Act::Search);
        c.fill(b, 12.0, PANEL.to(RAISED, l.hot));
        c.line(b, 12.0, EDGE, 1.0);
        c.icon('\u{e721}', R::new(b.x + 16.0, b.y, 20.0, b.h), 16, DIM);
        c.text("Search games and apps", R::new(b.x + 48.0, b.y, w - 60.0, b.h), regular(15), DIM, Align::Left);
        self.ring(c, b, 12.0, &l);
        self.corner(c, r, y + 28.0, b.right());
    }

    // ---------- Discover ----------

    fn discover(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Discover");
        let y = y + 96.0;
        let ready: Vec<Game> = self.games.iter().filter(|g| g.installed).cloned().collect();
        let all = self.games.clone();
        if all.is_empty() { return self.empty(c, r, y) }
        let picks: Vec<&Game> = if ready.is_empty() { all.iter().take(4).collect() } else { ready.iter().take(4).collect() };
        self.hero = self.hero.min(picks.len() - 1);
        let h = (self.height * 0.41).clamp(380.0, 520.0);
        let box_ = R::new(r.x + PAD, y, r.w - 2.0 * PAD, h);
        self.banner(c, box_, picks[self.hero]);
        if picks.len() > 1 {
            for i in 0..picks.len() {
                let d = R::new(box_.right() - 28.0 - (picks.len() - i) as f32 * 30.0, box_.bottom() - 46.0, 30.0, 30.0);
                let l = self.hit(d, 11, Act::Hero(i));
                let on = i == self.hero;
                c.fill(R::new(d.x + 4.0, d.y + 12.0, 22.0, 6.0), 3.0, WHITE.a(if on { 0.95 } else { 0.35 + 0.3 * l.hot }));
                self.ring(c, d.grow(-3.0), 6.0, &l);
            }
        }
        let mut y = box_.bottom() + 34.0;
        let rows: [(&str, Vec<Game>); 4] = [
            ("Recently played", ready.iter().filter(|g| g.last_played > 0).cloned().collect()),
            ("Favorites", all.iter().filter(|g| self.s.is_favorite(&g.id)).cloned().collect()),
            ("Installed, not played yet", ready.iter().filter(|g| g.last_played == 0).cloned().collect()),
            ("Play again", all.iter().filter(|g| !g.installed).take(24).cloned().collect()),
        ];
        for (i, (name, games)) in rows.iter().enumerate() {
            if !games.is_empty() { y = self.shelf(c, r, y, 20 + i as u32, name, games) + 30.0 }
        }
        y
    }

    fn empty(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        let b = R::new(r.x + PAD, y, r.w - 2.0 * PAD, 340.0);
        c.fill(b, 18.0, PANEL);
        c.line(b, 18.0, EDGE, 1.0);
        let (title, text) = if self.scanning || !self.scanned { ("Looking for your games", "Steam, Battle.net, Xbox, Epic Games and GOG are being checked.") } else { ("No games found on this PC", "Install a game with its launcher and scan again, or add a program yourself.") };
        c.text(title, R::new(b.x, b.y + 90.0, b.w, 40.0), bold(28), TEXT, Align::Center);
        c.text(text, R::new(b.x, b.y + 136.0, b.w, 26.0), regular(16), DIM, Align::Center);
        if self.scanned && !self.scanning {
            let x = self.button_at(c, b.x + b.w / 2.0 - 168.0, b.y + 196.0, 12, Act::Scan, Some('\u{e895}'), "Scan PC games", true);
            self.button_at(c, x, b.y + 196.0, 12, Act::Add { game: true }, Some('\u{e710}'), "Add a game", false);
        }
        b.bottom()
    }

    /// The large picture with the game's name and its buttons.
    fn banner(&mut self, c: &Canvas, b: R, g: &Game) {
        let k = 18.0;
        c.fade(b, k, &[(0.0, rgb(0x2b2f36)), (1.0, PANEL)], true);
        self.picture(c, &format!("{}#hero", g.id), &g.hero, b, k, 1.0, 0.3);
        c.fade(b, k, &[(0.0, BG.a(0.92)), (0.45, BG.a(0.45)), (0.8, BG.a(0.0))], true);
        c.fade(b, k, &[(0.0, BG.a(0.0)), (0.5, BG.a(0.0)), (1.0, BG.a(0.7))], false);
        c.line(b, k, EDGE, 1.0);
        let (x, y) = (b.x + 44.0, b.bottom() - 206.0);
        c.text(g.platform.name(), R::new(x, y - 8.0, 400.0, 24.0), semibold(15), DIM.to(TEXT, 0.5), Align::Left);
        c.text(&g.name, R::new(x, y + 18.0, b.w * 0.62, 62.0), bold(46), WHITE, Align::Left);
        let mut facts = vec![ago_text(g.last_played, now())];
        if g.minutes >= 60 { facts.push(format!("{} hours played", g.minutes / 60)) }
        if g.size > 0 { facts.push(size_text(g.size)) }
        c.text(&facts.join("   ·   "), R::new(x, y + 82.0, b.w * 0.62, 24.0), regular(16), TEXT.a(0.85), Align::Left);
        let y = y + 124.0;
        let next = self.button_at(c, x, y, 11, Act::Play(g.id.clone()), Some(if g.installed { '\u{e768}' } else { '\u{e896}' }), if g.installed { "Play" } else { "Install" }, true);
        let fav = self.s.is_favorite(&g.id);
        let next = self.button_at(c, next, y, 11, Act::Favorite(g.id.clone()), Some(if fav { '\u{eb52}' } else { '\u{eb51}' }), if fav { "In favorites" } else { "Add to favorites" }, false);
        if !matches!(self.page, Page::Game(_)) { self.button_at(c, next, y, 11, Act::Go(Page::Game(g.id.clone())), None, "Details", false); return }
        let mut next = next;
        if g.dir.as_ref().is_some_and(|d| d.is_dir()) { next = self.button_at(c, next, y, 11, Act::Folder(g.id.clone()), Some('\u{e838}'), "Open folder", false) }
        if g.manage.is_some() { next = self.button_at(c, next, y, 11, Act::Manage(g.id.clone()), Some('\u{e8a7}'), &format!("Show in {}", g.platform.name()), false) }
        if g.platform == Platform::Manual { self.button_at(c, next, y, 11, Act::Remove(g.id.clone()), Some('\u{e74d}'), "Remove from library", false); }
    }

    /// A titled row that scrolls sideways.
    fn shelf(&mut self, c: &Canvas, r: R, y: f32, sec: u32, name: &str, games: &[Game]) -> f32 {
        self.rack(c, r, y, sec, name, games.len(), &mut |ui, c, b, i| ui.card(c, &games[i], b, sec))
    }

    /// `n` cards in one row that scrolls sideways; `draw` gets the place of each.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rack(&mut self, c: &Canvas, r: R, y: f32, sec: u32, name: &str, n: usize, draw: &mut dyn FnMut(&mut Ui, &Canvas, R, usize)) -> f32 {
        c.text(name, R::new(r.x + PAD, y, 600.0, 32.0), semibold(20), TEXT, Align::Left);
        let view = R::new(r.x, y + 36.0, r.w, CARD.1 + 14.0);
        let all = n as f32 * (CARD.0 + GAP) - GAP;
        let mut s = self.lanes.get(&sec).copied().unwrap_or_default();
        s.max = (all + 2.0 * PAD - r.w).max(0.0);
        s.to = s.to.clamp(0.0, s.max);
        s.at = self.toward(s.at, s.to, 14.0, 0.4);
        self.lanes.insert(sec, s);
        if s.max > 0.0 {
            for (i, (icon, on)) in [('\u{e76b}', s.to > 0.5), ('\u{e76c}', s.to < s.max - 0.5)].into_iter().enumerate() {
                let b = R::new(r.right() - PAD - 84.0 + i as f32 * 44.0, y - 2.0, 40.0, 36.0);
                let l = self.hit(b, sec, Act::Slide(sec, i == 1));
                c.fill(b, 9.0, WHITE.a(0.06 + 0.08 * l.hot));
                c.icon(icon, b, 14, TEXT.a(if on { 1.0 } else { 0.3 }));
                self.ring(c, b, 9.0, &l);
            }
        }
        let clip = self.clip;
        (self.clip, self.lane) = (view.cut(clip), Some(sec));
        for i in 0..n { draw(self, c, R::new(r.x + PAD + i as f32 * (CARD.0 + GAP) - s.at, y + 44.0, CARD.0, CARD.1), i) }
        (self.clip, self.lane) = (clip, None);
        y + 44.0 + CARD.1
    }

    // ---------- Library ----------

    fn library(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Library");
        let y = y + 96.0;
        let mut x = r.x + PAD;
        x = self.chip(c, x, y, Act::Platform(None), "All games", self.platform.is_none() && !self.favorites);
        x = self.chip(c, x, y, Act::Favorites, "Favorites", self.favorites);
        for p in Platform::ALL { if self.games.iter().any(|g| g.platform == p) { x = self.chip(c, x, y, Act::Platform(Some(p)), p.name(), self.platform == Some(p)) } }
        let sort = format!("Sort: {}", SORTS[self.s.sort]);
        let widths = [c.g.text_width("Add game", semibold(15)) + 32.0, c.g.text_width(&sort, semibold(15)) + 32.0, 176.0];
        let right = r.right() - PAD;
        // a narrow window or many platforms: the second group gets a line of its own
        let y2 = if x > right - widths.iter().sum::<f32>() - 40.0 { y + 52.0 } else { y };
        self.chip(c, right - widths[0], y2, Act::Add { game: true }, "Add game", false);
        self.chip(c, right - widths[0] - 10.0 - widths[1], y2, Act::Sort, &sort, false);
        let t = R::new(right - widths[0] - widths[1] - 20.0 - widths[2], y2, widths[2], 40.0);
        let l = self.hit(t, 12, Act::Installed);
        c.fill(t, 10.0, WHITE.a(0.06 + 0.07 * l.hot));
        c.text("Installed only", R::new(t.x + 16.0, t.y, 110.0, t.h), semibold(15), TEXT, Align::Left);
        self.switch(c, t.right() - 50.0, t.y + 10.0, self.s.installed_only);
        self.ring(c, t, 10.0, &l);

        let games = self.filtered();
        let y = y2 + 62.0;
        let n = games.len();
        c.text(&format!("{n} game{}", if n == 1 { "" } else { "s" }), R::new(r.x + PAD, y, 300.0, 22.0), regular(15), DIM, Align::Left);
        let y = y + 34.0;
        if self.games.is_empty() { return self.empty(c, r, y) }
        if n == 0 { c.text("Nothing matches these filters.", R::new(r.x + PAD, y + 20.0, 600.0, 26.0), regular(16), DIM, Align::Left); return y + 60.0 }
        self.grid(c, r, y, 13, &games)
    }

    pub(super) fn filtered(&self) -> Vec<Game> {
        let mut v: Vec<Game> = self.games.iter().filter(|g| (g.installed || !self.s.installed_only) && self.platform.is_none_or(|p| p == g.platform) && (!self.favorites || self.s.is_favorite(&g.id))).cloned().collect();
        match self.s.sort { 1 => v.sort_by_key(|g| g.name.to_lowercase()), 2 => v.sort_by_key(|g| std::cmp::Reverse(g.size)), _ => {} } // the scan sorts by last played
        v
    }

    fn grid(&mut self, c: &Canvas, r: R, y: f32, sec: u32, games: &[Game]) -> f32 {
        let room = r.w - 2.0 * PAD;
        let cols = ((room + GAP) / (CARD.0 + GAP)).floor().max(1.0);
        let w = ((room - (cols - 1.0) * GAP) / cols).min(CARD.0 * 1.25);
        let h = w * 1.5 + 56.0;
        for (i, g) in games.iter().enumerate() {
            let (col, row) = (i % cols as usize, i / cols as usize);
            self.card(c, g, R::new(r.x + PAD + col as f32 * (w + GAP), y + row as f32 * (h + 14.0), w, h), sec);
        }
        y + games.len().div_ceil(cols as usize) as f32 * (h + 14.0)
    }

    fn chip(&mut self, c: &Canvas, x: f32, y: f32, act: Act, name: &str, on: bool) -> f32 {
        let r = R::new(x, y, c.g.text_width(name, semibold(15)) + 32.0, 40.0);
        let l = self.hit(r, 12, act);
        c.fill(r, 10.0, if on { rgb(0xf4f5f6) } else { WHITE.a(0.06 + 0.07 * l.hot) });
        c.text(name, r, semibold(15), if on { rgb(0x101113) } else { TEXT }, Align::Center);
        self.ring(c, r, 10.0, &l);
        r.right() + 10.0
    }

    pub(super) fn switch(&self, c: &Canvas, x: f32, y: f32, on: bool) {
        let r = R::new(x, y, 38.0, 20.0);
        c.fill(r, 10.0, if on { ACCENT } else { WHITE.a(0.2) });
        c.dot(if on { r.right() - 10.0 } else { r.x + 10.0 }, r.y + 10.0, 7.0, WHITE);
    }

    // ---------- one game ----------

    fn details(&mut self, c: &Canvas, r: R, y: f32, id: &str) -> f32 {
        let Some(g) = self.game(id).cloned() else {
            c.text("This game is no longer on this PC.", R::new(r.x + PAD, y + 40.0, 700.0, 30.0), semibold(20), TEXT, Align::Left);
            return y + 100.0;
        };
        let x = r.x + PAD;
        self.button(c, R::new(x, y + 28.0, 104.0, 44.0), 10, Act::Back, Some('\u{e72b}'), "Back", false);
        self.corner(c, r, y + 27.0, x + 104.0);
        let b = R::new(x, y + 92.0, r.w - 2.0 * PAD, (self.height * 0.56).clamp(460.0, 680.0));
        self.banner(c, b, &g);
        let mut facts = vec![("Platform", g.platform.name().to_string()), ("Last played", ago_text(g.last_played, now()).trim_start_matches("Played ").to_string())];
        if g.minutes > 0 { facts.push(("Time played", if g.minutes >= 60 { format!("{} h {} min", g.minutes / 60, g.minutes % 60) } else { format!("{} min", g.minutes) })) }
        if g.size > 0 { facts.push(("Size on disk", size_text(g.size))) }
        if let Some(d) = &g.dir { facts.push(("Folder", d.display().to_string())) }
        let mut y = b.bottom() + 26.0;
        for (k, v) in facts {
            c.text(k, R::new(x + 4.0, y, 170.0, 28.0), regular(16), DIM, Align::Left);
            c.text(&v, R::new(x + 180.0, y, r.w - 2.0 * PAD - 184.0, 28.0), semibold(16), TEXT, Align::Left);
            y += 34.0;
        }
        y
    }

    // ---------- Tools & Apps ----------

    fn apps_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Tools & Apps");
        let y = y + 96.0;
        self.chip(c, r.x + PAD, y, Act::Add { game: false }, "Add an app", false);
        c.text(&format!("{} installed", self.apps.len()), R::new(r.x + PAD + 134.0, y, 200.0, 40.0), regular(15), DIM, Align::Left);
        let apps = self.apps.clone();
        if apps.is_empty() { c.text("Reading the installed apps…", R::new(r.x + PAD, y + 66.0, 500.0, 26.0), regular(16), DIM, Align::Left) }
        self.tiles(c, r, y + 62.0, 14, &apps)
    }

    fn tiles(&mut self, c: &Canvas, r: R, y: f32, sec: u32, apps: &[AppRow]) -> f32 {
        let room = r.w - 2.0 * PAD;
        let cols = ((room + 14.0) / 314.0).floor().max(1.0);
        let w = (room - (cols - 1.0) * 14.0) / cols;
        for (i, a) in apps.iter().enumerate() {
            let t = R::new(r.x + PAD + (i % cols as usize) as f32 * (w + 14.0), y + (i / cols as usize) as f32 * 78.0, w, 64.0);
            self.app_tile(c, a, t, sec);
            if a.manual {
                let x = R::new(t.right() - 40.0, t.y + 16.0, 32.0, 32.0);
                let l = self.hit(x, sec + 100, Act::RemoveApp(a.row.clone()));
                c.icon('\u{e711}', x, 12, DIM.to(TEXT, l.hot));
                self.ring(c, x, 8.0, &l);
            }
        }
        y + apps.len().div_ceil(cols as usize) as f32 * 78.0
    }

    // ---------- Search ----------

    fn search(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        let w = (r.w - 2.0 * PAD).min(900.0);
        let b = R::new(r.x + (r.w - w) / 2.0, y + 28.0, w, 58.0);
        c.fill(b, 14.0, PANEL);
        c.line(b, 14.0, WHITE.a(0.3), 1.5);
        c.icon('\u{e721}', R::new(b.x + 20.0, b.y, 22.0, b.h), 19, TEXT);
        let q = self.query.clone();
        let text = R::new(b.x + 58.0, b.y, b.w - 120.0, b.h);
        if q.is_empty() { c.text("Type to search games and apps", text, regular(19), DIM, Align::Left) } else { c.text(&q, text, regular(19), TEXT, Align::Left) }
        let caret = c.g.text_width(&q, regular(19)).min(text.w);
        c.fill(R::new(text.x + caret + 1.0, b.y + 16.0, 2.0, b.h - 32.0), 0.0, ACCENT);
        if !q.is_empty() {
            let x = R::new(b.right() - 48.0, b.y + 11.0, 36.0, 36.0);
            let l = self.hit(x, 15, Act::ClearSearch);
            c.fill(x, 9.0, WHITE.a(0.1 * l.hot));
            c.icon('\u{e711}', x, 14, TEXT);
            self.ring(c, x, 9.0, &l);
        }
        self.corner(c, r, y + 34.0, b.right());
        let mut y = b.bottom() + 20.0;
        if self.pad && self.controller { y = self.keyboard(c, r.x + (r.w - 614.0) / 2.0, y) + 24.0 }
        if q.trim().is_empty() { return y }
        let games: Vec<Game> = self.games.iter().filter(|g| matches(&g.name, &q)).take(24).cloned().collect();
        let apps: Vec<AppRow> = self.apps.iter().filter(|a| matches(&a.name, &q)).take(24).cloned().collect();
        if !games.is_empty() { y = self.shelf(c, r, y, 30, "Games", &games) + 26.0 }
        if !apps.is_empty() {
            c.text("Apps", R::new(r.x + PAD, y, 400.0, 32.0), semibold(20), TEXT, Align::Left);
            y = self.tiles(c, r, y + 44.0, 31, &apps) + 18.0;
        }
        self.offer_shelves(c, r, y, !games.is_empty() || !apps.is_empty())
    }

    /// Letters for the controller. The keyboard types straight into the search box.
    pub(super) fn keyboard(&mut self, c: &Canvas, x: f32, y: f32) -> f32 {
        for (row, line) in ["1234567890", "qwertyuiop", "asdfghjkl\u{8}", "zxcvbnm  "].iter().enumerate() {
            for (i, ch) in line.trim_end().chars().chain((row == 3).then_some(' ')).enumerate() {
                let wide = ch == ' ';
                let r = R::new(x + i as f32 * 62.0, y + row as f32 * 54.0, if wide { 180.0 } else { 56.0 }, 48.0);
                let l = self.hit(r, 16, Act::Key(ch));
                c.fill(r, 9.0, WHITE.a(0.07 + 0.12 * l.hot));
                match ch { '\u{8}' => c.icon('\u{e750}', r, 17, TEXT), ' ' => c.text("Space", r, semibold(15), TEXT, Align::Center), _ => c.text(&ch.to_uppercase().to_string(), r, semibold(18), TEXT, Align::Center) }
                self.ring(c, r, 9.0, &l);
            }
        }
        y + 4.0 * 54.0
    }

    // ---------- Settings ----------

    fn settings(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Settings");
        let home = if self.home_button { "Opens the guide. Windows' Game Bar may open as well while another program is in front." } else { "This version of Windows does not give the button to programs. Use the shortcut below." };
        let rows: [(&str, &str, Result<bool, String>); 13] = [
            ("Audio", "Volume, microphone, and which device plays the sound.", Err("Open".into())),
            ("Interface size", "Applied on top of the size your screen's resolution gives.", Err(format!("{:.0}%", self.s.scale * 100.0))),
            ("Hide the taskbar automatically", "Move the pointer to the bottom edge to see it. On the controller, press View, or Down at the end of a page.", Ok(self.s.hide_bar)),
            ("Animations", "Follows Windows as well: off there is off here.", Ok(self.s.animations)),
            ("Download missing artwork", "Asks the game's own store for a cover this PC does not have. Kept on this PC.", Ok(self.s.download_art)),
            ("Xbox Home button", home, Ok(self.s.guide_button)),
            ("Guide shortcut", "Opens the guide from the keyboard, also over the traditional desktop.", Err(HOTKEYS[self.s.hotkey].0.into())),
            ("Guide over fullscreen games", "Off: the guide never appears over a game. On: it appears without taking the focus.", Ok(self.s.guide_over_games)),
            ("Windows Game Bar", "Choose in Windows whether the Home button opens the Game Bar too.", Err("Open".into())),
            ("Replace the Windows desktop", "Windows opens Gaming Desktop at sign-in instead of the desktop. \"Switch to desktop\" still works.", Ok(self.replaces)),
            ("Gaming Mode", "Choose the services it pauses and the apps it closes.", Err("Open".into())),
            ("Weather", "The city and state whose weather is shown at the top right.", Err(self.s.place.as_ref().map_or("Set your city".into(), |p| p.name()))),
            ("Pause the desktop while gaming", "Frees about 45 MB. For WinRust's desktop, and only while Gaming Desktop replaces the Windows desktop.", Ok(self.s.rest_desktop)),
        ];
        let mut y = y + 100.0;
        let w = (r.w - 2.0 * PAD).min(1100.0);
        for (i, (name, text, value)) in rows.into_iter().enumerate() {
            let b = R::new(r.x + PAD, y, w, 76.0);
            let l = self.hit(b, 17, match i { 0 => Act::Go(Page::Audio), 8 => Act::GameBar, 10 => Act::ChooseBoost, 11 => Act::Go(Page::Weather), _ => Act::Set(i - 1) });
            c.fill(b, 12.0, PANEL.to(RAISED, l.hot));
            c.line(b, 12.0, EDGE, 1.0);
            c.text(name, R::new(b.x + 22.0, b.y + 14.0, w - 320.0, 24.0), semibold(17), TEXT, Align::Left);
            c.text(text, R::new(b.x + 22.0, b.y + 40.0, w - 280.0, 22.0), regular(14), DIM, Align::Left);
            match value { Ok(on) => self.switch(c, b.right() - 62.0, b.y + 28.0, on), Err(t) => c.text(&t, R::new(b.right() - 262.0, b.y, 240.0, b.h), semibold(16), TEXT, Align::Right) }
            self.ring(c, b, 12.0, &l);
            y += 86.0;
        }
        y
    }
}
