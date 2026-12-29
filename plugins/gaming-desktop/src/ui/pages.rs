//! The pages: Discover, Library, Tools & Apps, Search, Settings and one game.
use super::*;

pub(super) const PAD: f32 = 36.0;
/// Where text and tiles begin at the left edge of the screen.
const SIDE: f32 = 61.0;
const CARD: (f32, f32) = (188.0, 338.0);
const GAP: f32 = 20.0;

impl Ui {
    pub(super) fn page(&mut self, c: &Canvas) {
        let all = R::new(0.0, 0.0, self.width, self.height);
        self.lane = None;
        self.paged = true;
        let faded = self.enter < 1.0;
        if faded { c.open_faded(all, self.enter) }
        if self.page == Page::Discover {
            (self.clip, self.scroll) = (all, Scroll::default());
            self.discover(c);
        } else { self.long_page(c) }
        if faded { c.close_faded() }
    }

    /// Everything but Discover: under the tabs, as long as it has to be, moved by the wheel and the focus.
    fn long_page(&mut self, c: &Canvas) {
        let r = R::new(SIDE - PAD, top::TOP, self.width - 2.0 * (SIDE - PAD), self.height - top::TOP);
        self.clip = r;
        let top = r.y - self.scroll.at + 22.0 * (1.0 - self.enter);
        let page = self.page.clone();
        // opened and closed by hand: a closure would hold self while the page changes it
        c.open(r);
        let bottom = match &page {
            Page::Discover => top,
            Page::Library => self.library(c, r, top),
            Page::Apps => self.apps_page(c, r, top),
            Page::Search => self.search(c, r, top),
            Page::Updates => self.updates_page(c, r, top),
            Page::Settings => self.settings(c, r, top),
            Page::Audio => self.audio_page(c, r, top),
            Page::Weather => self.weather_page(c, r, top),
            Page::Boost => self.boost_page(c, r, top),
            Page::Perf => self.perf_page(c, r, top),
            Page::Look => self.look_page(c, r, top),
            Page::Platforms => self.platforms_page(c, r, top),
            Page::Game(id) => self.details(c, r, top, id),
        };
        c.close();
        // the page goes away below the floating panels
        let low = self.foot() + 40.0;
        c.fade(R::new(0.0, self.height - low, self.width, low), 0.0, &[(0.0, bg().a(0.0)), (0.35, bg().a(0.82)), (1.0, bg().a(0.96))], false);
        self.scroll.max = (bottom - top + self.foot() - r.h).max(0.0);
        if self.scroll.to > self.scroll.max { self.scroll.to = self.scroll.max; self.busy.set(true) }
    }

    /// What the floating panels, and a taskbar that stays, cover at the bottom.
    pub(super) fn foot(&self) -> f32 { 132.0 + if self.s.bar == 1 { 62.0 } else { 0.0 } }

    pub(super) fn head(&mut self, c: &Canvas, r: R, y: f32, title: &str) { c.text(title, R::new(r.x + PAD, y + 24.0, 700.0, 52.0), bold(34), TEXT, Align::Left) }

    fn empty(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        let b = R::new(r.x + PAD, y, r.w - 2.0 * PAD, 340.0);
        c.fill(b, 18.0, panel());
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

    fn chip(&mut self, c: &Canvas, x: f32, y: f32, act: Act, name: &str, on: bool) -> f32 { self.chip_in(c, x, y, 12, act, name, on) }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn chip_in(&mut self, c: &Canvas, x: f32, y: f32, sec: u32, act: Act, name: &str, on: bool) -> f32 {
        let r = R::new(x, y, c.g.text_width(name, semibold(15)) + 36.0, 42.0);
        let l = self.hit(r, sec, act);
        c.fill(r, 21.0, if on { accent().a(0.18) } else { panel().to(raised(), l.hot) });
        c.line(r, 21.0, if on { accent() } else { EDGE }, if on { 2.0 } else { 1.0 });
        c.text(name, r, semibold(15), TEXT, Align::Center);
        self.ring(c, r, 21.0, &l);
        r.right() + 10.0
    }

    pub(super) fn switch(&self, c: &Canvas, x: f32, y: f32, on: bool) {
        let r = R::new(x, y, 38.0, 20.0);
        c.fill(r, 10.0, if on { accent() } else { WHITE.a(0.2) });
        c.dot(if on { r.right() - 10.0 } else { r.x + 10.0 }, r.y + 10.0, 7.0, WHITE);
    }

    // ---------- one game ----------

    fn details(&mut self, c: &Canvas, r: R, y: f32, id: &str) -> f32 {
        let x = r.x + PAD;
        let Some(g) = self.game(id).cloned() else {
            c.text("This game is no longer on this PC.", R::new(x, y + 40.0, 700.0, 30.0), semibold(20), TEXT, Align::Left);
            return y + 100.0;
        };
        self.button(c, R::new(x, y + 20.0, 112.0, 46.0), 10, Act::Back, Some('\u{e72b}'), "Back", false);
        let by = self.title_block(c, &g, x + 4.0, &|v| y + v - 60.0, 0.0);
        let mut at = self.play_button(c, &g, x + 4.0, by);
        let fav = self.s.is_favorite(&g.id);
        at = self.button_at(c, at, by + 4.0, 11, Act::Favorite(g.id.clone()), Some(if fav { '\u{e735}' } else { '\u{e734}' }), if fav { "In favorites" } else { "Add to favorites" }, false);
        if g.dir.as_ref().is_some_and(|d| d.is_dir()) { at = self.button_at(c, at, by + 4.0, 11, Act::Folder(g.id.clone()), Some('\u{e838}'), "Open folder", false) }
        if g.manage.is_some() { at = self.button_at(c, at, by + 4.0, 11, Act::Manage(g.id.clone()), Some('\u{e8a7}'), &format!("Show in {}", g.platform.name()), false) }
        if g.platform == Platform::Manual { self.button_at(c, at, by + 4.0, 11, Act::Remove(g.id.clone()), Some('\u{e74d}'), "Remove from library", false); }

        let mut facts = vec![("Platform", g.platform.name().to_string()), ("Last played", ago_text(g.last_played, now()).trim_start_matches("Played ").to_string())];
        if g.minutes > 0 { facts.push(("Time played", if g.minutes >= 60 { format!("{} h {} min", g.minutes / 60, g.minutes % 60) } else { format!("{} min", g.minutes) })) }
        if g.size > 0 { facts.push(("Size on disk", size_text(g.size))) }
        if let Some(d) = &g.dir { facts.push(("Folder", d.display().to_string())) }
        let b = R::new(x, by + 110.0, (r.w - 2.0 * PAD).min(980.0), facts.len() as f32 * 40.0 + 36.0);
        self.glass(c, b, 18.0);
        for (i, (k, v)) in facts.into_iter().enumerate() {
            let y = b.y + 18.0 + i as f32 * 40.0;
            c.text(k, R::new(b.x + 26.0, y, 170.0, 40.0), regular(17), DIM, Align::Left);
            c.text(&v, R::new(b.x + 200.0, y, b.w - 226.0, 40.0), semibold(17), TEXT, Align::Left);
        }
        b.bottom()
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
        c.fill(b, 14.0, panel());
        c.line(b, 14.0, WHITE.a(0.3), 1.5);
        c.icon('\u{e721}', R::new(b.x + 20.0, b.y, 22.0, b.h), 19, TEXT);
        let q = self.query.clone();
        let text = R::new(b.x + 58.0, b.y, b.w - 120.0, b.h);
        if q.is_empty() { c.text("Type to search games and apps", text, regular(19), DIM, Align::Left) } else { c.text(&q, text, regular(19), TEXT, Align::Left) }
        let caret = c.g.text_width(&q, regular(19)).min(text.w);
        c.fill(R::new(text.x + caret + 1.0, b.y + 16.0, 2.0, b.h - 32.0), 0.0, accent());
        if !q.is_empty() {
            let x = R::new(b.right() - 48.0, b.y + 11.0, 36.0, 36.0);
            let l = self.hit(x, 15, Act::ClearSearch);
            c.fill(x, 9.0, WHITE.a(0.1 * l.hot));
            c.icon('\u{e711}', x, 14, TEXT);
            self.ring(c, x, 9.0, &l);
        }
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
}
