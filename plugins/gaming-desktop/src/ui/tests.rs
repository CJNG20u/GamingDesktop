//! The interface without a window: pages are really drawn (into a picture), so the items and the focus are the real ones.
use super::*;
use crate::pad::Button;
use nav::Dir;

fn game(i: usize, installed: bool) -> Game {
    Game { id: format!("t:{i}"), name: format!("Test {i}"), platform: if i % 2 == 0 { Platform::Steam } else { Platform::Epic }, installed, dir: None, size: 1 << (30 + i % 4), last_played: (100 - i) as u64, minutes: 90, cover: Art::default(), hero: Art::default(), launch: Launch::Open(format!("test://{i}")), manage: None }
}

struct Bench { g: Gfx, s: Surface, ui: Ui, size: (u32, u32) }
impl Bench {
    fn new(w: u32, h: u32, n: usize) -> Bench {
        let g = Gfx::new().unwrap();
        let s = Surface::picture(&g, w, h).unwrap();
        let mut ui = Ui::new(Settings { animations: false, download_art: false, ..Settings::default() }, Loader::new(false, || {}));
        ui.games = (0..n).map(|i| game(i, i % 5 != 4)).collect();
        ui.apps = (0..30).map(|i| AppRow { name: format!("App {i}"), row: format!("C:\\none\\{i}.exe"), manual: false }).collect();
        ui.scanned = true;
        let mut b = Bench { g, s, ui, size: (w, h) };
        b.draw();
        b
    }
    fn draw(&mut self) {
        let k = crate::shot::scale(self.size.0, self.size.1, 1.0);
        for _ in 0..3 { self.s.frame(&self.g, k, |c| self.ui.draw(c, self.size.0 as f32 / k, self.size.1 as f32 / k)).unwrap() }
    }
    fn press(&mut self, b: Button) -> Vec<Effect> { let e = self.ui.button_pressed(b, false); self.draw(); e }
    fn focused(&self) -> Hit { let f = self.ui.view.focus.clone().unwrap(); self.ui.view.hits.iter().find(|h| (h.sec, &h.act) == (f.0, &f.1)).cloned().unwrap() }
}

#[test]
fn the_controller_reaches_every_item_of_every_page() {
    for page in [Page::Discover, Page::Library, Page::Apps, Page::Settings, Page::Updates, Page::Search, Page::Game("t:0".into())] {
        let mut b = Bench::new(1920, 1080, 14);
        b.ui.controller = true;
        b.ui.page = page.clone();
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
        let missed: Vec<_> = b.ui.view.hits.iter().filter(|h| !seen.contains(&(h.sec, h.act.clone()))).map(|h| (h.sec, h.act.clone())).collect();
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
        for page in [Page::Discover, Page::Library, Page::Apps, Page::Settings, Page::Updates, Page::Game("t:0".into())] {
            let mut b = Bench::new(w, h, 14);
            b.ui.page = page.clone();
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
