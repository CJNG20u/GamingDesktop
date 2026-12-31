//! The interface without a window: pages are really drawn (into a picture), so the items and the focus are the real ones.
use super::*;
use crate::pad::Button;
use nav::Dir;

pub(super) fn game(i: usize, installed: bool) -> Game {
    Game { id: format!("t:{i}"), name: format!("Test {i}"), platform: if i.is_multiple_of(2) { Platform::Steam } else { Platform::Epic }, installed, dir: None, size: 1 << (30 + i % 4), last_played: (100 - i) as u64, minutes: 90, cover: Art::default(), hero: Art::default(), wide: Art::default(), launch: Launch::Open(format!("test://{i}")), manage: None }
}

pub(super) struct Bench { pub g: Gfx, pub s: Surface, pub ui: Ui, pub size: (u32, u32) }
impl Bench {
    pub fn new(w: u32, h: u32, n: usize) -> Bench {
        let g = Gfx::new().unwrap();
        let s = Surface::picture(&g, w, h).unwrap();
        let mut ui = Ui::new(Settings { bar: 1, animations: false, download_art: false, ..Settings::default() }, Loader::new(false, || {}));
        ui.games = (0..n).map(|i| game(i, i % 5 != 4)).collect();
        ui.apps = (0..30).map(|i| AppRow { name: format!("App {i}"), row: format!("C:\\none\\{i}.exe"), manual: false }).collect();
        ui.scanned = true;
        ui.sound = [("out", 40), ("mic", 70)].map(|(n, l)| system::Sound { level: Some(l), muted: false, devices: (0..3).map(|i| system::Device { id: format!("{n}{i}"), name: format!("Device {i}"), default: i == 0 }).collect() });
        let mut b = Bench { g, s, ui, size: (w, h) };
        b.draw();
        b
    }
    pub fn draw(&mut self) {
        let k = crate::shot::scale(self.size.0, self.size.1, self.ui.s.scale);
        for _ in 0..3 { self.s.frame(&self.g, k, |c| self.ui.draw(c, self.size.0 as f32 / k, self.size.1 as f32 / k)).unwrap() }
    }
    pub fn press(&mut self, b: Button) -> Vec<Effect> { let e = self.ui.button_pressed(b, false); self.draw(); e }
    pub fn focused(&self) -> Hit { let f = self.ui.view.focus.clone().unwrap(); self.ui.view.hits.iter().find(|h| (h.sec, &h.act) == (f.0, &f.1)).cloned().unwrap() }
}

#[test]
fn the_controller_reaches_every_item_of_every_page() {
    for page in [Page::Discover, Page::Library, Page::Apps, Page::Settings, Page::Audio, Page::Boost, Page::Weather, Page::Updates, Page::Perf, Page::Look, Page::Platforms, Page::Search, Page::Game("t:0".into())] {
        let mut b = Bench::new(1920, 1080, 14);
        b.ui.launchers = launchers();
        b.ui.controller = true;
        b.ui.page = page.clone();
        b.ui.found_choices(some_choices());
        b.draw();
        b.press(Button::Go(Dir::Right));
        // walk everywhere the four directions lead
        let mut seen: std::collections::HashSet<Id> = Default::default();
        let mut open = vec![b.ui.view.focus.clone().unwrap()];
        while let Some(at) = open.pop() {
            if !seen.insert(at.clone()) { continue }
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                b.ui.view.focus = Some(at.clone());
                b.press(Button::Go(d));
                open.push(b.ui.view.focus.clone().unwrap());
            }
        }
        let missed: Vec<_> = b.ui.view.hits.iter().filter(|h| h.sec != STAR && !seen.contains(&(h.sec, h.act.clone()))).map(|h| (h.sec, h.act.clone())).collect();
        assert!(missed.is_empty(), "{page:?}: {missed:?}");
    }
}

#[test]
fn the_focus_is_always_brought_onto_the_screen() {
    let mut b = Bench::new(1920, 1080, 40);
    b.ui.page = Page::Library;
    b.draw();
    b.press(Button::Go(Dir::Down));
    for i in 0..60 {
        b.press(Button::Go(if i % 4 == 3 { Dir::Right } else { Dir::Down }));
        let r = b.focused().r;
        assert!(r.y >= 0.0 && r.bottom() <= 1080.0, "{i}: {r:?}");
    }
}

#[test]
fn a_press_plays_the_game_and_b_goes_back() {
    let mut b = Bench::new(1920, 1080, 6);
    b.press(Button::Go(Dir::Right));
    let e = b.press(Button::A);
    assert_eq!(e, [Effect::Launch { id: Some("t:0".into()), name: "Test 0".into(), what: Launch::Open("test://0".into()) }]);
    b.ui.act(Act::Go(Page::Game("t:1".into())));
    b.press(Button::B);
    assert_eq!(b.ui.page, Page::Discover);
    b.press(Button::Next);
    assert_eq!(b.ui.page, Page::Library);
}

#[test]
fn a_game_that_is_not_installed_does_not_count_as_played() {
    let mut b = Bench::new(1920, 1080, 6);
    assert!(matches!(&b.ui.act(Act::Play("t:4".into()))[..], [Effect::Launch { id: None, .. }]));
}

#[test]
fn a_pointer_that_lies_still_does_not_disturb_the_controller() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.point(600.0, 700.0, false);
    b.press(Button::Go(Dir::Right));
    assert!(!b.ui.point(600.0, 700.0, false) && b.ui.pad);
    assert!(b.ui.point(601.0, 700.0, false) && !b.ui.pad);
}

#[test]
fn down_and_enter_open_the_first_search_result() {
    let mut b = Bench::new(1920, 1080, 6);
    for c in "app 12".chars() { b.ui.typed(c) }
    b.draw();
    b.press(Button::Go(Dir::Down));
    assert_eq!(b.ui.view.focus, Some((31, Act::RunApp("C:\\none\\12.exe".into()))));
}

fn update(id: &str, optional: bool) -> crate::updates::Found { crate::updates::Found { id: id.into(), title: id.into(), optional, ..Default::default() } }

#[test]
fn one_press_looks_and_installs_what_is_recommended() {
    use crate::updates::Msg;
    let mut b = Bench::new(1920, 1080, 6);
    assert_eq!(b.ui.act(Act::Update(UpdateAct::Start)), [Effect::LookForUpdates]);
    assert!(b.ui.act(Act::Update(UpdateAct::Start)).is_empty(), "only one at a time");
    assert_eq!(b.ui.updates.heard(Msg::Found(vec![update("a", false), update("driver", true)], false)), [Effect::InstallUpdates(vec!["a".into()])]);
    b.ui.updates.heard(Msg::Install { n: 1, of: 1, percent: 50 });
    assert!(b.ui.act(Act::Update(UpdateAct::Cancel)).is_empty(), "an installation is left to finish");
    b.ui.updates.heard(Msg::Done { installed: vec!["a".into()], failed: 0, restart: false });
    assert_eq!(b.ui.updates.found.as_ref().unwrap().len(), 1);
    // only a driver is left: it waits to be chosen
    assert_eq!(b.ui.act(Act::Update(UpdateAct::Start)), [Effect::LookForUpdates]);
    assert!(b.ui.updates.heard(Msg::Found(vec![update("driver", true)], false)).is_empty());
    b.ui.act(Act::Update(UpdateAct::Pick("driver".into())));
    assert_eq!(b.ui.act(Act::Update(UpdateAct::Install)), [Effect::InstallUpdates(vec!["driver".into()])]);
}

#[test]
fn the_pc_restarts_only_after_a_second_press() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.updates.heard(crate::updates::Msg::Found(vec![], true));
    let press = || Act::Update(UpdateAct::Restart);
    assert!(b.ui.act(press()).is_empty());
    b.ui.act(Act::Go(Page::Library));
    assert!(b.ui.act(press()).is_empty(), "something else was pressed in between");
    assert_eq!(b.ui.act(press()), [Effect::Restart]);
}

#[test]
fn filters_sort_and_search() {
    let mut b = Bench::new(1920, 1080, 10);
    assert_eq!(b.ui.filtered().len(), 8); // two are not installed
    b.ui.act(Act::Installed);
    assert_eq!(b.ui.filtered().len(), 10);
    b.ui.act(Act::Platform(Some(Platform::Epic)));
    assert!(b.ui.filtered().iter().all(|g| g.platform == Platform::Epic));
    b.ui.act(Act::Favorite("t:3".into()));
    b.ui.act(Act::Favorites);
    assert_eq!(b.ui.filtered().len(), 1);
    b.ui.act(Act::Platform(None));
    b.ui.act(Act::Sort);
    b.ui.act(Act::Sort);
    assert!(b.ui.filtered().windows(2).all(|w| w[0].size >= w[1].size));
    for c in "test 7".chars() { b.ui.typed(c) }
    b.draw();
    assert_eq!((b.ui.page.clone(), b.ui.query.as_str()), (Page::Search, "test 7"));
    assert_eq!(b.ui.view.hits.iter().filter(|h| h.sec == 30).count(), 1);
}

#[test]
fn a_click_hits_what_is_seen_and_nothing_scrolled_away() {
    let mut b = Bench::new(1920, 1080, 40);
    b.ui.page = Page::Library;
    b.draw();
    b.ui.wheel(-900.0, false);
    b.draw();
    for h in b.ui.view.hits.clone() {
        let r = h.r.cut(h.clip);
        if r.w < 2.0 || r.h < 2.0 { continue }
        b.ui.point(r.x + r.w / 2.0, r.y + r.h / 2.0, false);
        assert!(b.ui.view.hover.is_some());
    }
    b.ui.point(-5.0, -5.0, false);
    assert!(b.ui.view.hover.is_none());
}

/// The items on the screen neither leave it nor lie on each other, at every size.
#[test]
fn the_layout_holds_at_every_size() {
    for (w, h) in [(1280, 720), (1366, 768), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160), (1280, 1024)] {
        for page in [Page::Discover, Page::Library, Page::Apps, Page::Settings, Page::Audio, Page::Boost, Page::Weather, Page::Updates, Page::Perf, Page::Look, Page::Platforms, Page::Game("t:0".into())] {
            let mut b = Bench::new(w, h, 14);
            b.ui.launchers = launchers();
            b.ui.page = page.clone();
            b.ui.found_choices(some_choices());
            b.draw();
            let hits: Vec<&Hit> = b.ui.view.hits.iter().filter(|h| h.sec != 2 && h.lane.is_none()).collect();
            for (i, a) in hits.iter().enumerate() {
                assert!(a.r.x >= 0.0 && a.r.right() <= b.ui.width + 0.5, "{w}x{h} {page:?} {:?} {:?}", a.act, a.r);
                for o in &hits[i + 1..] {
                    let both = a.r.cut(o.r);
                    assert!(both.w < 1.0 || both.h < 1.0 || a.page != o.page, "{w}x{h} {page:?}: {:?} over {:?}", a.act, o.act);
                }
            }
        }
    }
}

#[test]
fn nothing_moves_when_nothing_happens() {
    let mut b = Bench::new(1920, 1080, 14);
    b.draw();
    assert!(!b.ui.moving());
}

#[test]
fn the_performance_page_shows_what_is_measured_and_every_drive() {
    use crate::perf::*;
    let start = Instant::now();
    for scale in SCALES { for drives in [1, 2, 3] {
        let mut b = Bench::new(1920, 1080, 6);
        b.ui.page = Page::Perf;
        b.ui.s.scale = scale;
        b.ui.drives = (0..drives).map(|i| system::Drive { name: format!("{i}:"), free: 200 << 30, total: 900 << 30 }).collect();
        assert_eq!(b.ui.perf.now(), Default::default(), "nothing measured, nothing claimed");
        for i in 0..200 {
            let wave = |a: f32, b: f32| a + b * (i as f32 / 7.0).sin();
            let gpu = Gpu { name: "Test card".into(), load: Some(wave(90.0, 8.0)), temp: Some(wave(66.0, 3.0)), used: 8 << 30, total: 16 << 30 };
            b.ui.heard(Sample { at: start + std::time::Duration::from_secs(i), cpu: wave(48.0, 14.0), used: 8 << 30, total: 32 << 30, gpu: Some(gpu) });
        }
        b.draw();
        let now = b.ui.perf.now();
        assert_eq!((now.ram, now.vram, b.ui.perf.card()), (Some(25.0), Some(50.0), Some("Test card")));
        let at = |a: Act| b.ui.view.hits.iter().find(|h| h.sec == 27 && h.act == a).unwrap().r;
        let (speed, boost) = (at(Act::Speed), at(Act::Boost));
        assert!(boost.y > speed.bottom() + 62.0 + 60.0 * drives as f32, "{scale} {drives}: {speed:?} {boost:?}");
        assert!(!b.ui.moving());
        if let Some(f) = std::env::var_os("GD_TILES") { crate::art::save_png(&std::path::Path::new(&f).join(format!("tiles-{scale}-{drives}.png")), &b.s.pixels().unwrap()).unwrap() }
        // a card that tells nothing: said so, not shown as zero
        b.ui.heard(Sample { at: start + std::time::Duration::from_secs(201), cpu: 5.0, used: 1, total: 2, gpu: None });
        assert_eq!((b.ui.perf.now().gpu, b.ui.perf.now().vram, stats::percent(None)), (None, None, "—".to_string()));
        b.draw();
    } }
}

pub(super) fn launchers() -> Vec<Launcher> { ["Steam", "Xbox", "Epic Games", "Battle.net", "GOG Galaxy"].map(|name| Launcher { name, platform: None, icon: None, open: Launch::Open(name.into()) }).into() }

pub(super) fn pin(name: &str, exe: &str) -> system::Pin { system::Pin { name: name.into(), row: format!("{name}.lnk"), icon: exe.into(), exe: exe.into(), what: Launch::Open(format!("{name}.lnk")) } }

#[test]
fn a_pin_starts_its_app_and_an_open_window_takes_its_place() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.pins = vec![pin("Files", r"C:\w\files.exe"), pin("Web", r"C:\w\web.exe")];
    b.draw();
    let bar = |b: &Bench| b.ui.view.hits.iter().filter(|h| h.sec == taskbar::SEC_BAR).map(|h| h.act.clone()).collect::<Vec<_>>();
    assert!(bar(&b).contains(&Act::Pin("Files.lnk".into())));
    assert_eq!(b.ui.act(Act::Pin("Web.lnk".into())), [Effect::Launch { id: None, name: "Web".into(), what: Launch::Open("Web.lnk".into()) }]);
    let win = |h, exe: &str| system::Win { hwnd: h, title: format!("Window {h}"), exe: exe.into() };
    b.ui.windows = vec![win(1, r"C:\w\other.exe"), win(2, r"c:\W\WEB.exe"), win(3, r"C:\w\web.exe")];
    b.draw();
    assert_eq!(bar(&b)[2..6], [Act::Pin("Files.lnk".into()), Act::Window(2), Act::Window(3), Act::Window(1)]);
}

#[test]
fn a_full_taskbar_keeps_its_buttons_apart_and_covers_the_page() {
    for (w, h) in [(1280, 720), (1280, 1024), (1920, 1080), (3440, 1440)] {
        let mut b = Bench::new(w, h, 40);
        b.ui.page = Page::Library;
        b.ui.windows = (0..60).map(|i| system::Win { hwnd: i, title: "Window".into(), exe: format!("{i}.exe") }).collect();
        b.draw();
        let hits: Vec<Hit> = b.ui.view.hits.iter().filter(|h| h.sec == taskbar::SEC_BAR).cloned().collect();
        for (i, a) in hits.iter().enumerate() {
            assert!(a.r.x >= 0.0 && a.r.right() <= b.ui.width + 0.5 && a.r.y >= b.ui.height - BAR - 0.5, "{w}x{h} {:?}", a.act);
            for o in &hits[i + 1..] { assert!(a.r.cut(o.r).w < 1.0 || a.r.cut(o.r).h < 1.0, "{w}x{h} {:?} over {:?}", a.act, o.act) }
        }
        let dock = b.ui.dock;
        assert!(dock.x >= 0.0 && dock.right() <= b.ui.width);
        for x in (0..dock.w as i32).step_by(7) {
            b.ui.point(dock.x + x as f32, dock.y + 28.0, false);
            assert!(b.ui.view.hover.as_ref().is_none_or(|h| h.0 == taskbar::SEC_BAR), "the page is reached through the bar at {x}");
        }
    }
}

#[test]
fn view_jumps_into_the_taskbar_and_back() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.controller = true;
    b.ui.pins = vec![pin("Files", r"C:\w\files.exe"), pin("Web", r"C:\w\web.exe")];
    b.draw();
    b.press(Button::Go(Dir::Right));
    let was = b.ui.view.focus.clone();
    assert!(was.is_some());
    b.press(Button::View);
    assert_eq!(b.focused().act, Act::Pin("Files.lnk".into()));
    if let Some(f) = std::env::var_os("GD_DOCK") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
    b.press(Button::Go(Dir::Right));
    assert!(matches!(&b.press(Button::A)[..], [Effect::Launch { name, .. }] if name == "Web"));
    b.press(Button::B);
    assert_eq!((b.ui.view.focus.clone(), b.ui.page.clone()), (was.clone(), Page::Discover), "B only leaves the taskbar");
    b.press(Button::View);
    b.press(Button::View);
    assert_eq!(b.ui.view.focus, was);
}

#[test]
fn the_windows_key_brings_the_taskbar_for_the_pointer_too() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.s.bar = 0;
    b.ui.pins = vec![pin("Files", r"C:\w\files.exe")];
    let up = |b: &mut Bench| { b.draw(); b.ui.dock.h > 0.0 };
    let key = |b: &mut Bench| { b.ui.windows_key(); up(b) };
    b.ui.point(900.0, 500.0, false);
    assert!(!up(&mut b));
    assert!(key(&mut b) && !key(&mut b), "and again: away");
    assert!(key(&mut b));
    b.ui.point(900.0, 600.0, false);
    assert!(up(&mut b), "it waits for the pointer");
    let r = b.ui.view.hits.iter().find(|h| matches!(h.act, Act::Pin(_))).unwrap().r;
    assert!(matches!(&b.ui.click(r.x + r.w / 2.0, r.y + r.h / 2.0, false)[..], [Effect::Launch { name, .. }] if name == "Files"));
    b.ui.point(900.0, 500.0, false);
    assert!(!up(&mut b), "used");
    assert!(key(&mut b));
    b.ui.click(5.0, 600.0, false);
    assert!(!up(&mut b), "a click beside it");
    assert!(key(&mut b));
    b.press(Button::B);
    assert!(!up(&mut b), "Esc");
    b.ui.s.bar = 2;
    assert!(!key(&mut b) && b.ui.page == Page::Apps, "without a taskbar: all apps");
}

#[test]
fn the_search_offers_what_is_not_installed() {
    use crate::stores::{Answer, Offer};
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.controller = true;
    let both = || vec![Platform::Steam, Platform::Xbox];
    for c in "test".chars() { b.ui.typed(c) }
    assert!(b.ui.shop_for(both).is_none(), "still typing");
    std::thread::sleep(std::time::Duration::from_millis(650));
    assert_eq!(b.ui.shop_for(both), Some(("test".into(), both())));
    assert!(b.ui.shop_for(both).is_none(), "asked once");
    let offer = |id: &str, name: &str, platform| Offer { id: id.into(), name: name.into(), platform, price: "$5.00".into(), owned: false, cover: Art::default(), open: Launch::Open(id.into()) };
    b.ui.offered(Answer { query: "tes".into(), platform: Platform::Steam, offers: Some(vec![offer("old", "Test old", Platform::Steam)]) });
    b.ui.offered(Answer { query: "test".into(), platform: Platform::Xbox, offers: None });
    b.ui.offered(Answer { query: "test".into(), platform: Platform::Steam, offers: Some((0..12).map(|i| offer(&format!("o{i}"), &format!("TEST: {i}"), Platform::Steam)).collect()) });
    b.draw();
    let shown: Vec<_> = b.ui.view.hits.iter().filter_map(|h| match &h.act { Act::Offer(o) => Some(o.clone()), _ => None }).collect();
    // 0 to 3 and 5 are installed, 4 is not
    assert_eq!(shown, ["o4", "o6", "o7", "o8", "o9", "o10", "o11"]);
    b.press(Button::Go(Dir::Down));
    for _ in 0..6 { if !matches!(b.focused().act, Act::Offer(_)) { b.press(Button::Go(Dir::Down)); } }
    let r = b.focused().r;
    assert!(r.y >= 0.0 && r.bottom() <= 1080.0, "and sees it: {r:?}");
    assert!(matches!(b.focused().act, Act::Offer(_)), "the controller gets there: {:?}", b.focused().act);
    assert!(matches!(&b.press(Button::A)[..], [Effect::Launch { id: None, name, .. }] if name == "Steam"));
    b.ui.act(Act::ClearSearch);
    b.ui.shop_for(both);
    b.draw();
    assert!(!b.ui.view.hits.iter().any(|h| matches!(h.act, Act::Offer(_))));
}

#[test]
fn up_and_down_go_through_the_page_before_they_leave_it() {
    for page in [Page::Audio, Page::Settings, Page::Apps, Page::Look] {
        let mut b = Bench::new(1920, 1080, 14);
        b.ui.page = page.clone();
        b.ui.pad = true;
        b.draw();
        b.press(Button::Go(Dir::Down));
        for _ in 0..3 { b.press(Button::Go(Dir::Down)); assert!(b.focused().page, "{page:?}") }
        for _ in 0..3 { b.press(Button::Go(Dir::Up)); assert!(b.focused().page, "{page:?}") }
        for _ in 0..3 { b.press(Button::Go(Dir::Up)); }
        assert_eq!(b.focused().sec, top::SEC, "{page:?}: then the tabs");
    }
}

#[test]
fn the_taskbar_hides_until_it_is_wanted() {
    assert_eq!(BARS[Settings::default().bar], "Auto-hide");
    let mut b = Bench::new(1920, 1080, 14);
    b.ui.s.bar = 0;
    b.ui.controller = true;
    b.ui.pins = vec![pin("Files", r"C:\w\files.exe")];
    let up = |b: &mut Bench| { b.draw(); b.ui.dock.h > 0.0 && b.ui.dock.bottom() <= 1080.0 };
    let at = |b: &mut Bench, x: f32, y: f32| { b.ui.point(x, y, false); up(b) };
    assert!(!at(&mut b, 900.0, 500.0));
    if let Some(f) = std::env::var_os("GD_HIDDEN") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
    assert!(!at(&mut b, 900.0, 1040.0), "not yet at the edge");
    assert!(at(&mut b, 900.0, 1078.0));
    assert!(at(&mut b, 900.0, 1030.0), "it stays while the pointer is on it");
    assert!(!at(&mut b, 900.0, 900.0));
    assert!(at(&mut b, 100.0, 1078.0), "the whole bottom edge brings it");
    assert!(!b.ui.view.hits.is_empty() && !at(&mut b, 100.0, 700.0));
    // the controller: down through the page, up again
    b.press(Button::Go(Dir::Right));
    for _ in 0..12 { if !b.ui.in_bar() { b.press(Button::Go(Dir::Down)); } }
    assert!(b.ui.in_bar() && up(&mut b));
    b.press(Button::Go(Dir::Down));
    assert!(b.ui.in_bar(), "down again stays there");
    b.press(Button::B);
    assert!(!b.ui.in_bar() && !up(&mut b));
    b.press(Button::View);
    assert!(up(&mut b));
    b.press(Button::Go(Dir::Up));
    assert!(!b.ui.in_bar() && !up(&mut b));
}

pub(super) fn some_choices() -> boost_page::Choices {
    let apps = crate::closer::APPS.iter().take(9).enumerate().map(|(i, a)| crate::closer::Running { name: a.0, memory: (i as u64) << 27 }).collect();
    boost_page::Choices { apps, services: (0..crate::boost::GROUPS.len()).step_by(2).collect() }
}

#[test]
fn gaming_mode_asks_what_to_stop_before_it_starts() {
    use crate::boost::Msg;
    let mut b = Bench::new(1920, 1080, 2);
    b.ui.controller = true;
    b.ui.pad = true;
    b.draw();
    b.ui.open_popup(popup::Popup::Me);
    b.draw();
    assert_eq!(b.press(Button::A), [Effect::LookForChoices], "the switch only opens the page");
    b.ui.found_choices(some_choices());
    b.draw();
    assert_eq!((b.ui.page.clone(), b.focused().act), (Page::Boost, Act::StartBoost));
    assert_eq!(b.press(Button::A), [Effect::Boost(true)]);
    assert!(b.press(Button::A).is_empty(), "Windows is still asking");
    b.ui.boost.heard(Msg::Working);
    assert!(b.press(Button::A).is_empty());
    b.ui.boost.heard(Msg::On { services: 9, apps: 5 });
    b.ui.found_choices(Default::default());
    b.draw();
    assert!(b.ui.view.hits.iter().any(|h| h.act == Act::PickService(0)), "a paused service stays on the page");
    if let Some(f) = std::env::var_os("GD_BOOST") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
    b.ui.act(Act::Go(Page::Discover));
    b.draw();
    let again = |b: &mut Bench| { b.ui.open_popup(popup::Popup::Me); b.draw(); b.press(Button::A) };
    assert_eq!(again(&mut b), [Effect::Boost(false)], "off at once");
    assert!(again(&mut b).is_empty(), "they are still starting");
    b.ui.boost.heard(Msg::Off(Some("Permission was not given".into())));
    assert_eq!(again(&mut b), [Effect::LookForChoices]);
}

#[test]
fn services_are_paused_and_apps_left_open_until_chosen_otherwise() {
    let mut b = Bench::new(1920, 1080, 2);
    let all = crate::boost::GROUPS.len();
    assert_eq!(b.ui.chosen_services(), (0..all).collect::<Vec<_>>());
    assert!(b.ui.s.close_apps.is_empty());
    b.ui.act(Act::ChooseBoost);
    b.ui.found_choices(some_choices());
    assert_eq!(b.ui.act(Act::PickService(1)), [Effect::Save]);
    assert!(!b.ui.chosen_services().contains(&1) && b.ui.chosen_services().len() == all - 1);
    b.ui.act(Act::PickService(1));
    assert_eq!(b.ui.chosen_services().len(), all);
    let name = "Adobe Creative Cloud";
    assert_eq!(b.ui.act(Act::PickApp(name)), [Effect::Save]);
    assert_eq!(b.ui.s.close_apps, [name]);
    b.ui.found_choices(Default::default());
    b.draw();
    assert!(b.ui.view.hits.iter().any(|h| h.act == Act::PickApp(name)), "a picked app is listed when it does not run");
    b.ui.act(Act::PickApp(name));
    b.draw();
    assert!(b.ui.s.close_apps.is_empty() && !b.ui.view.hits.iter().any(|h| matches!(h.act, Act::PickApp(_))));
}

#[test]
fn a_city_is_typed_found_and_shown_at_the_top_right() {
    use crate::weather::{Now, Place};
    let place = |city: &str, region: &str| Place { city: city.into(), region: region.into(), country: "United States".into(), lat: 1.0, lon: 2.0 };
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.s.fahrenheit = true;
    b.draw();
    let at = |b: &Bench| b.ui.view.hits.iter().find(|h| h.sec == top::SEC && h.act == Act::Go(Page::Weather)).map(|h| h.r);
    assert!(at(&b).is_none(), "without a city there is nothing to show");
    assert!(b.ui.weather_due().is_none(), "nothing is asked without a city");
    b.ui.act(Act::Go(Page::Weather));
    for ch in "Miami, FL".chars() { b.ui.typed(ch) }
    assert_eq!((b.ui.page.clone(), b.ui.weather.typed.as_str(), b.ui.query.as_str()), (Page::Weather, "Miami, FL", ""));
    assert!(b.ui.city_due().is_none(), "typing has to rest first");
    b.ui.city_found("Miami", Some(vec![place("Old", "")]));
    assert!(b.ui.act(Act::PickPlace(0)).is_empty(), "an answer to something else is not used");
    b.ui.city_found("Miami, FL", Some(vec![place("Miami", "Florida"), place("Miami", "Oklahoma")]));
    b.draw();
    assert_eq!(b.ui.act(Act::PickPlace(1)), [Effect::Save]);
    let chosen = b.ui.weather_due().unwrap();
    assert_eq!(chosen.name(), "Miami, Oklahoma");
    assert!(b.ui.weather_due().is_none(), "asked once");
    for (i, code) in [0u8, 2, 61, 73, 95, 0].into_iter().enumerate() {
        b.ui.weather_came(&chosen, Some(Now { celsius: 25.0, code, day: i < 5 }));
        b.draw();
        assert!(at(&b).is_some_and(|r| r.x > 1400.0 && r.bottom() < 90.0), "{:?}", at(&b));
        if let Some(d) = std::env::var_os("GD_WEATHER") { crate::art::save_png(&std::path::Path::new(&d).join(format!("weather-{i}.png")), &b.s.pixels().unwrap()).unwrap() }
    }
    assert_eq!(b.ui.act(Act::ForgetPlace), [Effect::Save]);
    b.ui.weather_came(&chosen, None);
    assert!(b.ui.s.place.is_none() && b.ui.weather_due().is_none());
}

#[test]
fn the_apps_button_shows_and_hides_the_apps() {
    let mut b = Bench::new(1920, 1080, 6);
    let r = b.ui.view.hits.iter().find(|h| h.act == Act::Drawer).unwrap().r;
    let click = |b: &mut Bench| { b.ui.click(r.x + 9.0, r.y + 9.0, false); b.draw(); b.ui.page.clone() };
    assert_eq!([click(&mut b), click(&mut b), click(&mut b), click(&mut b)], [Page::Apps, Page::Discover, Page::Apps, Page::Discover]);
    assert!(!b.ui.back(), "nothing piled up behind Discover");
    b.ui.act(Act::Go(Page::Library));
    assert_eq!([click(&mut b), click(&mut b)], [Page::Apps, Page::Discover], "from any page it closes to Discover");
    // the controller stays on the button and presses it again
    b.ui.controller = true;
    b.press(Button::View);
    b.ui.view.focus = Some((taskbar::SEC_BAR, Act::Drawer));
    b.press(Button::A);
    assert_eq!((b.ui.page.clone(), b.focused().act), (Page::Apps, Act::Drawer));
    if let Some(f) = std::env::var_os("GD_DRAWER") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
    b.press(Button::A);
    assert_eq!((b.ui.page.clone(), b.focused().act), (Page::Discover, Act::Drawer));
}

#[test]
fn a_slider_follows_the_pointer_and_the_controller() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.page = Page::Audio;
    b.draw();
    let level = |mic| Act::Sound(SoundAct::Level { mic });
    let row = b.ui.view.hits.iter().find(|h| h.act == level(false)).unwrap().r;
    assert!(b.ui.grab(row.x + 62.0, row.y + 50.0));
    assert_eq!(b.ui.drag(row.x + 62.0), [Effect::Level { mic: false, to: 0 }]);
    assert_eq!(b.ui.drag(row.x + 9000.0), [Effect::Level { mic: false, to: 100 }], "it holds on outside its row");
    assert_eq!(b.ui.slider_under(), Some(false));
    assert!(b.ui.drop_slider() && b.ui.drag(row.x).is_empty() && !b.ui.drop_slider());
    // the controller: the first press only shows the ring
    b.ui.view.focus = Some((22, level(true)));
    assert!(b.press(Button::Go(Dir::Right)).is_empty());
    assert_eq!(b.press(Button::Go(Dir::Right)), [Effect::Level { mic: true, to: 75 }]);
    assert_eq!(b.press(Button::A), [Effect::Mute { mic: true }]);
    b.press(Button::Go(Dir::Down));
    assert_eq!(b.focused().act, Act::Sound(SoundAct::Mute { mic: true }));
    if let Some(f) = std::env::var_os("GD_AUDIO") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
}

#[test]
fn only_another_device_is_switched_to() {
    let mut b = Bench::new(1920, 1080, 6);
    let pick = |id: &str| Act::Sound(SoundAct::Device(id.into()));
    assert!(b.ui.act(pick("out0")).is_empty() && b.ui.act(pick("gone")).is_empty());
    assert_eq!(b.ui.act(pick("mic2")), [Effect::Device("mic2".into())]);
    b.ui.sound = Default::default();
    b.ui.page = Page::Audio;
    b.draw();
    assert!(b.ui.turn(false, 5).is_empty() && !b.ui.view.hits.iter().any(|h| matches!(h.act, Act::Sound(_))), "nothing to turn without a device");
}

#[test]
fn the_speed_tile_starts_stops_and_forgets_half_results() {
    use crate::speed::*;
    let mut b = Bench::new(1920, 1080, 2);
    b.ui.controller = true;
    b.ui.pad = true;
    b.ui.page = Page::Perf;
    b.ui.view.focus = Some((27, Act::Speed));
    b.draw();
    assert_eq!(b.press(Button::A), [Effect::Speed(true)]);
    let r = Reading { stage: Stage::Up, ping: Some(14.0), down: Some(2345.6), up: Some(1234.5), part: 0.7, used: 1_400_000_000 };
    b.ui.speed.heard(Msg::Now(r));
    b.draw();
    if let Some(f) = std::env::var_os("GD_TILES") { crate::art::save_png(&std::path::Path::new(&f).join("tiles-speed.png"), &b.s.pixels().unwrap()).unwrap() }
    assert_eq!(b.press(Button::A), [Effect::Speed(false)], "the controller stays on the tile");
    assert!(b.press(Button::A).is_empty(), "it is still stopping");
    b.ui.speed.heard(Msg::End(End::Stopped));
    assert_eq!(b.press(Button::A), [Effect::Speed(true)]);
    b.ui.speed.heard(Msg::Now(r));
    b.ui.speed.heard(Msg::End(End::Done));
    b.draw();
    assert!(!b.ui.moving() && !b.ui.speed.running);
}

#[test]
fn replacing_the_desktop_is_switched_both_ways() {
    let mut b = Bench::new(1920, 1080, 2);
    b.ui.page = Page::Settings;
    b.draw();
    assert!(b.ui.view.hits.iter().any(|h| h.act == Act::Set(8)), "the switch is on the page");
    assert_eq!(b.ui.act(Act::Set(8)), [Effect::Replace(true)]);
    b.ui.replaces = true;
    assert_eq!(b.ui.act(Act::Set(8)), [Effect::Replace(false)]);
}

#[test]
fn the_power_menu_is_reached_by_controller_and_holds_the_focus() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.controller = true;
    b.ui.pins = vec![pin("Files", r"C:\w\files.exe")];
    b.draw();
    b.press(Button::Go(Dir::Right));
    b.press(Button::View);
    for _ in 0..8 { b.press(Button::Go(Dir::Right)); }
    let opener = b.ui.view.focus.clone();
    assert_eq!(b.focused().act, Act::Power(PowerAct::Menu));
    if let Some(f) = std::env::var_os("GD_POWER_DOCK") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
    assert!(b.press(Button::A).is_empty());
    assert_eq!(b.focused().act, Act::Power(PowerAct::Lock));
    if let Some(f) = std::env::var_os("GD_POWER") { crate::art::save_png(std::path::Path::new(&f), &b.s.pixels().unwrap()).unwrap() }
    for d in [Dir::Left, Dir::Up, Dir::Down] { b.press(Button::Go(d)); assert_eq!(b.focused().act, Act::Power(PowerAct::Lock)) }
    for x in [Button::X, Button::Y, Button::View, Button::Next] { assert!(b.press(x).is_empty()); }
    b.ui.typed('a');
    assert_eq!((b.focused().act, b.ui.page.clone()), (Act::Power(PowerAct::Lock), Page::Discover));
    b.press(Button::B);
    assert_eq!(b.ui.view.focus, opener, "B only closes the menu");
    for (n, e, asks) in [(0, Effect::Lock, false), (1, Effect::Sleep, false), (2, Effect::Restart, true), (3, Effect::TurnOff, true), (4, Effect::SignOut, true)] {
        b.press(Button::A);
        for _ in 0..n { b.press(Button::Go(Dir::Right)); }
        if asks {
            assert!(b.press(Button::A).is_empty(), "{e:?} asks first");
            assert_eq!(b.focused().act, Act::Shut, "and a second A ends nothing");
            assert!(b.press(Button::A).is_empty());
            assert_eq!(b.ui.view.focus, opener);
            b.press(Button::A);
            for _ in 0..n { b.press(Button::Go(Dir::Right)); }
            b.press(Button::A);
            b.press(Button::Go(Dir::Right));
        }
        assert_eq!(b.press(Button::A), [e]);
        assert_eq!(b.ui.view.focus, opener);
    }
}

#[test]
fn a_click_beside_the_power_menu_only_closes_it() {
    let mut b = Bench::new(1920, 1080, 6);
    let at = |b: &Bench, a: PowerAct| { let r = b.ui.view.hits.iter().find(|h| h.act == Act::Power(a)).unwrap().r; (r.x + 10.0, r.y + 10.0) };
    let menu = at(&b, PowerAct::Menu);
    let open = |b: &mut Bench| { assert!(b.ui.click(menu.0, menu.1, false).is_empty()); b.draw(); };
    open(&mut b);
    let off = at(&b, PowerAct::Off);
    assert!(b.ui.click(60.0, 900.0, false).is_empty() && b.ui.page == Page::Discover);
    b.draw();
    assert!(b.ui.view.hits.iter().any(|h| h.act == Act::Power(PowerAct::Menu)));
    open(&mut b);
    assert!(b.ui.click(off.0, off.1, false).is_empty());
    b.draw();
    let sure = at(&b, PowerAct::Sure(popup::Ending::Off));
    assert_eq!(b.ui.click(sure.0, sure.1, false), [Effect::TurnOff]);
}
