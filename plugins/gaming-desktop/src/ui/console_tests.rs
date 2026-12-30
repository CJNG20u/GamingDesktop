//! The console layout of 0.2: tabs, the row of games, the floating panels, the small panels and the guide.
use super::{popup::{Ending, Popup}, tests::*, *};
use crate::pad::Button;
use guide::View_;
use nav::Dir;
use std::collections::HashSet;

fn on_pad(n: usize) -> Bench {
    let mut b = Bench::new(1920, 1080, n);
    b.ui.controller = true;
    b.press(Button::Go(Dir::Right));
    b
}

#[test]
fn the_shoulder_buttons_go_round_all_tabs() {
    let mut b = on_pad(6);
    let pages = [Page::Library, Page::Apps, Page::Search, Page::Settings, Page::Discover];
    for p in &pages { b.press(Button::Next); assert_eq!(b.ui.page, *p) }
    for p in [Page::Settings, Page::Search, Page::Apps, Page::Library, Page::Discover] { b.press(Button::Prev); assert_eq!(b.ui.page, p) }
    // from a page below a tab: to the tab beside it
    b.ui.act(Act::Go(Page::Look));
    b.press(Button::Next);
    assert_eq!(b.ui.page, Page::Discover);
    // on the tabs the focus goes along
    b.ui.view.focus = Some((top::SEC, Act::Go(Page::Discover)));
    b.press(Button::Next);
    assert_eq!(b.focused().act, Act::Go(Page::Library));
}

#[test]
fn the_focused_game_is_the_one_the_page_shows() {
    let mut b = on_pad(14);
    assert_eq!(b.focused().act, Act::Play("t:0".into()));
    b.press(Button::Go(Dir::Down));
    assert_eq!((b.focused().sec, b.focused().act), (discover::TILES, Act::Play("t:0".into())));
    for _ in 0..2 { b.press(Button::Go(Dir::Right)); }
    assert_eq!(b.ui.selected().unwrap().id, "t:2");
    let size = |b: &Bench, id: &str| b.ui.view.hits.iter().find(|h| h.sec == discover::TILES && h.act == Act::Play(id.into())).unwrap().r;
    assert!(size(&b, "t:2").w > size(&b, "t:1").w * 1.4, "the chosen one is larger");
    b.press(Button::Go(Dir::Up));
    assert_eq!((b.focused().sec, b.focused().act), (11, Act::Play("t:2".into())), "Play is for that game");
    b.press(Button::Go(Dir::Down));
    assert_eq!(b.focused().act, Act::Play("t:2".into()), "and back to where it was");
    b.press(Button::Go(Dir::Down));
    b.press(Button::Go(Dir::Up));
    assert_eq!(b.focused().act, Act::Play("t:2".into()), "from the cards too");
    // to the last one, and Add Game after it: always on the screen
    for _ in 0..14 { b.press(Button::Go(Dir::Right)); let r = b.focused().r; assert!(r.x >= 0.0 && r.right() <= 1920.0, "{:?} {r:?}", b.focused().act) }
    assert_eq!(b.focused().act, Act::Add { game: true });
    // X is the star
    b.press(Button::Go(Dir::Left));
    let id = b.ui.selected().unwrap().id.clone();
    assert_eq!(b.press(Button::X), [Effect::Save]);
    assert!(b.ui.s.is_favorite(&id));
}

#[test]
fn the_pointer_chooses_a_game_without_losing_it() {
    let mut b = Bench::new(1920, 1080, 6);
    for (from, to) in [(0, 3), (3, 1), (1, 2)] {
        b.ui.chosen = Some(format!("t:{from}"));
        b.draw();
        let r = b.ui.view.hits.iter().find(|h| h.sec == discover::TILES && h.act == Act::Play(format!("t:{to}"))).unwrap().r;
        for x in [r.x + 2.0, r.x + r.w / 2.0, r.right() - 2.0] {
            b.ui.chosen = Some(format!("t:{from}"));
            b.draw();
            b.ui.point(x, r.bottom() - 6.0, false);
            b.draw();
            assert_eq!(b.ui.selected().unwrap().id, format!("t:{to}"));
            b.ui.point(x + 0.5, r.bottom() - 6.0, false);
            b.draw();
            assert_eq!(b.ui.selected().unwrap().id, format!("t:{to}"), "it grew under the pointer, not away from it");
        }
    }
    // the star does not start the game
    let star = b.ui.view.hits.iter().find(|h| h.sec == STAR).unwrap().r;
    assert_eq!(b.ui.click(star.x + 9.0, star.y + 9.0, false), [Effect::Save]);
}

#[test]
fn without_games_there_is_a_picture_and_a_way_to_get_some() {
    let mut b = Bench::new(1920, 1080, 0);
    for scanned in [false, true] {
        b.ui.scanned = scanned;
        b.draw();
        assert!(b.ui.view.hits.iter().any(|h| h.act == Act::Add { game: true }));
        assert_eq!(b.ui.view.hits.iter().any(|h| h.act == Act::Scan), scanned);
    }
    // the hills, not a black screen: lit in the middle, dark below
    let p = b.s.pixels().unwrap();
    let light = |x: usize, y: usize| { let i = (y * 1920 + x) * 4; p.px[i..i + 3].iter().map(|v| *v as u32).sum::<u32>() };
    assert!(light(1300, 420) > 60 && light(1300, 420) > light(1300, 940), "{} {}", light(1300, 420), light(1300, 940));
    for page in [Page::Library, Page::Platforms, Page::Game("gone".into())] { b.ui.page = page; b.draw() }
    b.ui.draw_the_guide_for_test(&b.g);
}

#[test]
fn a_game_without_artwork_gets_the_plain_picture() {
    let mut b = Bench::new(1920, 1080, 3);
    let t = Instant::now();
    while !b.ui.pictures_ready() && t.elapsed().as_secs() < 10 { std::thread::sleep(std::time::Duration::from_millis(20)); b.draw() }
    b.draw();
    assert!(b.ui.scene_name().starts_with("plain"), "{}", b.ui.scene_name());
    assert!(!b.ui.moving());
}

#[test]
fn the_picture_behind_everything_brings_its_glass_and_comes_back_when_that_is_lost() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let f = std::env::temp_dir().join(format!("gaming-desktop-scene-{}.png", std::process::id()));
    art::save_png(&f, &crate::backdrop::hills(320, 180, 0x101820, 0x3ee07a)).unwrap();
    let mut b = Bench::new(1920, 1080, 1);
    b.ui.games[0].hero = Art { files: vec![f.clone()], ..Default::default() };
    b.ui.drop_pictures(); // the bench has drawn it without one already
    let id = b.ui.games[0].id.clone();
    let settle = |b: &mut Bench| { let t = Instant::now(); loop { b.draw(); if (b.ui.scene_name() == id && b.ui.pictures_ready()) || t.elapsed().as_secs() > 10 { return } std::thread::sleep(std::time::Duration::from_millis(10)) } };
    settle(&mut b);
    let count = |b: &Bench, end: &str| b.ui.shown.iter().filter(|(k, s)| k.id == format!("{id}{end}") && s.bitmap.is_some()).count();
    assert_eq!((b.ui.scene_name(), count(&b, "#scene"), count(&b, "#glass")), (id.clone(), 1, 1));
    // one half went with the clearing up
    b.ui.shown.retain(|k, _| !k.id.ends_with("#glass"));
    b.ui.scene = Default::default();
    settle(&mut b);
    assert_eq!((b.ui.scene_name(), count(&b, "#scene"), count(&b, "#glass")), (id.clone(), 1, 1));
    std::fs::remove_file(f).unwrap();
}

#[test]
fn the_disabled_taskbar_is_nowhere() {
    let mut b = on_pad(6);
    b.ui.s.bar = 2;
    b.ui.pins = vec![pin("Files", r"C:\w\files.exe")];
    b.draw();
    let none = |b: &Bench| b.ui.view.hits.iter().all(|h| h.sec != taskbar::SEC_BAR) && !b.ui.in_bar();
    assert!(none(&b));
    b.press(Button::View);
    for _ in 0..12 { b.press(Button::Go(Dir::Down)); assert!(none(&b)) }
    b.ui.point(900.0, 1079.0, false);
    b.draw();
    assert!(none(&b));
    // switched off while the focus is in it
    b.ui.s.bar = 1;
    b.draw();
    b.press(Button::View);
    assert!(b.ui.in_bar());
    b.ui.s.bar = 2;
    b.draw();
    assert!(none(&b));
}

#[test]
fn the_layout_settings_are_switched_and_kept() {
    let mut b = Bench::new(1920, 1080, 2);
    b.ui.s.bar = 0;
    for bar in [1, 2, 0] { assert_eq!(b.ui.act(Act::Set(1)), [Effect::Save]); assert_eq!(b.ui.s.bar, bar) }
    for (i, get) in [(13, (|s: &Settings| s.hints) as fn(&Settings) -> bool), (14, |s| s.reduced)] {
        let was = get(&b.ui.s);
        for page in [Page::Settings, Page::Look] { b.ui.page = page; b.draw(); assert!(b.ui.view.hits.iter().any(|h| h.act == Act::Set(i))) }
        assert_eq!(b.ui.act(Act::Set(i)), [Effect::Save]);
        assert_ne!(get(&b.ui.s), was);
        b.draw();
    }
    assert_eq!(b.ui.act(Act::Look(LookAct::Backdrop(1))), [Effect::PickPicture], "there is no picture yet");
    assert_eq!(b.ui.s.backdrop, 0);
    assert_eq!(b.ui.act(Act::Look(LookAct::Backdrop(2))), [Effect::Save]);
    b.draw();
    assert!(b.ui.scene_name().starts_with("plain"));
}

/// The user's own wish: how busy the PC is stands on the Performance page and in the guide, over no other page.
#[test]
fn only_the_performance_page_shows_the_load() {
    let mut b = Bench::new(1920, 1080, 2);
    (b.ui.s.backdrop, b.ui.s.bar) = (2, 0);
    for page in [Page::Settings, Page::Library, Page::Apps, Page::Search, Page::Look, Page::Platforms, Page::Audio, Page::Weather, Page::Boost, Page::Updates, Page::Game("t:1".into()), Page::Perf] {
        b.ui.page = page.clone();
        let mut shot = |cpu: f32| { b.ui.heard(crate::perf::Sample { at: Instant::now(), cpu, used: 1 << 30, total: 4 << 30, gpu: None }); b.draw(); b.s.pixels().unwrap().px };
        let _ = shot(10.0);
        let same = shot(10.0) == shot(90.0);
        assert_eq!((same, b.ui.shows_load()), (page != Page::Perf, page == Page::Perf), "{page:?}");
        assert!(b.ui.view.hits.iter().all(|h| h.act != Act::Set(12)), "no switch for it either");
    }
}

/// Only the games and the top bar: the user's own wish. What was there is in the menu of the person.
#[test]
fn discover_shows_only_games_and_the_top_bar() {
    let mut b = Bench::new(1920, 1080, 6);
    (b.ui.s.backdrop, b.ui.s.bar) = (2, 0);
    let low = |b: &mut Bench, on: bool| { b.ui.s.hints = on; b.draw(); b.s.pixels().unwrap().px[(960 * 1920) * 4..].to_vec() };
    assert!(low(&mut b, true) == low(&mut b, false), "no panels at the bottom");
    assert!(b.ui.view.hits.iter().all(|h| [top::SEC, taskbar::SEC_BAR, 11, discover::TILES, STAR].contains(&h.sec)));
    assert!(!b.ui.shows_load(), "nothing to measure for");
    b.ui.open_popup(Popup::Me);
    b.draw();
    let four: Vec<Act> = b.ui.view.hits.iter().take(4).map(|h| h.act.clone()).collect();
    assert_eq!(four, [Act::Boost, Act::Go(Page::Perf), Act::Go(Page::Look), Act::Go(Page::Platforms)]);
    for page in [Page::Perf, Page::Look, Page::Platforms] {
        b.ui.open_popup(Popup::Me);
        b.ui.act(Act::Go(page.clone()));
        b.draw();
        assert!(b.ui.page == page && b.ui.popup.is_none() && b.ui.shows_load() == (page == Page::Perf));
    }
}

#[test]
fn the_menu_of_the_person_stays_on_the_screen() {
    for (w, h) in [(1280, 720), (1920, 1080), (1280, 1024), (3440, 1440)] { for scale in SCALES {
        let mut b = Bench::new(w, h, 3);
        b.ui.s.scale = scale;
        b.draw();
        let r = b.ui.popup_area(&Popup::Me);
        assert!(r.bottom() <= b.ui.height && r.h > 360.0, "{w}x{h} {scale}: {r:?} in {}", b.ui.height);
    } }
}

#[test]
fn the_hints_speak_of_the_device_in_use() {
    let mut b = on_pad(6);
    assert_eq!(b.ui.hint_keys()[0], ("A", "Play"));
    b.press(Button::Go(Dir::Up));
    assert_eq!(b.ui.hint_keys().map(|k| k.1), ["Select", "Back", "Options"]);
    b.ui.keys = true;
    b.press(Button::Go(Dir::Down));
    assert_eq!(b.ui.hint_keys()[1], ("Esc", "Back"));
    b.ui.point(500.0, 500.0, false);
    assert_eq!(b.ui.hint_keys()[2], ("Right-click", "Options"));
}

/// Everything the four directions lead to from what has the focus.
fn walk(b: &mut Bench, guide: bool) -> (HashSet<Id>, Vec<Id>) {
    let at = |b: &Bench| if guide { b.ui.guide.focus.clone() } else { b.ui.view.focus.clone() };
    let set = |b: &mut Bench, f: Id| if guide { b.ui.guide.focus = Some(f) } else { b.ui.view.focus = Some(f) };
    let (mut seen, mut open) = (HashSet::new(), vec![at(b).unwrap()]);
    while let Some(f) = open.pop() {
        if !seen.insert(f.clone()) { continue }
        for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] { set(b, f.clone()); b.ui.button_pressed(Button::Go(d), guide); open.push(at(b).unwrap()) }
    }
    let hits = if guide { &b.ui.guide.hits } else { &b.ui.view.hits };
    (seen, hits.iter().map(|h| (h.sec, h.act.clone())).collect())
}

#[test]
fn every_small_panel_holds_the_focus_and_gives_it_back() {
    let mut b = on_pad(6);
    let was = b.ui.view.focus.clone();
    b.ui.say("Something happened");
    b.ui.say("Starting something…");
    assert!(b.ui.unread && b.ui.log.len() == 1, "what is only under way is no news");
    for p in [Popup::Power, Popup::Sure(Ending::Off), Popup::Game("t:1".into()), Popup::More, Popup::Bell, Popup::Pad, Popup::Me] {
        for (w, h) in [(1920, 1080), (1280, 720), (3440, 1440)] {
            b.size = (w, h);
            b.s = Surface::picture(&b.g, w, h).unwrap();
            b.ui.act(Act::Open(p.clone()));
            b.draw();
            let (seen, hits) = walk(&mut b, false);
            assert!(!hits.is_empty() && hits.iter().all(|h| seen.contains(h)) && seen.iter().all(|s| s.0 == popup::SEC), "{p:?}: {seen:?}");
            for h in &b.ui.view.hits { assert!(h.r.x >= 0.0 && h.r.y >= 0.0 && h.r.right() <= b.ui.width && h.r.bottom() <= b.ui.height, "{p:?} {:?}", h.r) }
            b.press(Button::B);
            assert_eq!((b.ui.view.focus.clone(), b.ui.page.clone()), (was.clone(), Page::Discover), "{p:?}");
        }
    }
    assert!(!b.ui.unread, "the bell was opened");
    b.ui.act(Act::ClearLog);
    b.ui.act(Act::Open(Popup::Bell));
    b.press(Button::A);
    b.press(Button::B);
    assert_eq!(b.ui.view.focus, was);
}

#[test]
fn menu_opens_the_options_of_the_game_that_is_chosen() {
    let mut b = on_pad(6);
    b.press(Button::Go(Dir::Down));
    b.press(Button::Go(Dir::Right));
    let tile = b.ui.view.focus.clone();
    b.press(Button::Menu);
    assert_eq!(b.ui.popup, Some(Popup::Game("t:1".into())));
    b.press(Button::Menu);
    assert_eq!((b.ui.popup.clone(), b.ui.view.focus.clone()), (None, tile), "Menu again closes it");
    b.press(Button::Menu);
    b.press(Button::Go(Dir::Down));
    assert_eq!(b.press(Button::A), [Effect::Save]);
    assert!(b.ui.s.is_favorite("t:1") && b.ui.popup.is_none());
    b.ui.view.focus = Some((top::SEC, Act::Go(Page::Discover)));
    b.press(Button::Menu);
    assert_eq!(b.ui.popup, Some(Popup::More));
    b.press(Button::B);
    let r = b.ui.view.hits.iter().find(|h| h.sec == discover::TILES && h.act == Act::Play("t:2".into())).unwrap().r;
    b.ui.right_click(r.x + 9.0, r.y + 90.0);
    assert_eq!(b.ui.popup, Some(Popup::Game("t:2".into())));
}

impl Ui {
    fn scene_name(&self) -> String { self.scene_now().unwrap_or_default() }
    fn draw_the_guide_for_test(&mut self, g: &Gfx) {
        let (w, h) = guide_size(1.0);
        let s = Surface::picture(g, w, h).unwrap();
        for _ in 0..2 { s.frame(g, 1.0, |c| self.draw_guide(c)).unwrap() }
    }
}

/// With every setting of the taskbar, and with nothing to show in it too.
#[test]
fn the_guide_is_reached_everywhere_and_goes_back_step_by_step() {
    for bar in [0, 1, 2] { for n in [0, 6] {
        let mut b = Bench::new(1920, 1080, n);
        b.ui.s.bar = bar;
        b.ui.controller = true;
        b.ui.windows = (0..n as isize).map(|i| system::Win { hwnd: i, title: format!("Window {i}"), exe: format!(r"C:\w\{i}.exe") }).collect();
        b.ui.guide_open = true;
        b.ui.open_guide();
        b.ui.draw_the_guide_for_test(&b.g);
        b.ui.button_pressed(Button::Go(Dir::Down), true);
        for (view, open) in [(View_::Main, None), (View_::Power, Some(PowerAct::Menu)), (View_::Sure(Ending::Restart), Some(PowerAct::Restart))] {
            if let Some(a) = open { assert!(b.ui.act(Act::Power(a)).is_empty()) }
            assert_eq!(b.ui.guide_view, view);
            b.ui.draw_the_guide_for_test(&b.g);
            let start = b.ui.guide.focus.clone();
            let (seen, hits) = walk(&mut b, true);
            assert!(hits.iter().all(|h| seen.contains(h)), "{view:?}: {:?}", hits.iter().filter(|h| !seen.contains(h)).collect::<Vec<_>>());
            for (i, a) in b.ui.guide.hits.iter().enumerate() {
                assert!(a.r.right() <= guide::GUIDE_W && a.r.bottom() <= guide::GUIDE_H);
                for o in &b.ui.guide.hits[i + 1..] { let r = a.r.cut(o.r); assert!(r.w < 1.0 || r.h < 1.0, "{:?} over {:?}", a.act, o.act) }
            }
            b.ui.guide.focus = start;
        }
        assert_eq!(b.ui.guide.focus.as_ref().unwrap().1, Act::Shut, "the harmless answer first");
        assert!(b.ui.button_pressed(Button::B, true).is_empty() && b.ui.guide_view == View_::Power);
        assert!(b.ui.button_pressed(Button::B, true).is_empty() && b.ui.guide_view == View_::Main);
        assert_eq!(b.ui.button_pressed(Button::B, true), [Effect::CloseGuide]);
        assert_eq!(b.ui.act(Act::Power(PowerAct::Sure(Ending::SignOut))), [Effect::SignOut]);
        assert_eq!(b.ui.act(Act::Go(Page::Settings)), [Effect::Gaming]);
    } }
}

#[test]
fn the_guide_leads_back_to_the_running_game() {
    let mut b = Bench::new(1920, 1080, 3);
    b.ui.games[1].dir = Some(r"C:\Games\One".into());
    let win = |h, exe: &str| system::Win { hwnd: h, title: "W".into(), exe: exe.into() };
    b.ui.windows = vec![win(7, r"C:\Games\One two\x.exe"), win(8, r"C:\other.exe")];
    assert_eq!(b.ui.playing(), None, "a folder whose name only begins the same");
    b.ui.windows.push(win(9, r"c:\games\one\bin\GAME.exe"));
    assert_eq!(b.ui.playing(), Some((9, "Test 1".into())));
    b.ui.guide_open = true;
    b.ui.open_guide();
    b.ui.draw_the_guide_for_test(&b.g);
    assert_eq!(b.ui.guide.hits[0].act, Act::Window(9));
    assert_eq!(b.ui.act(Act::Boost), [Effect::Boost(true)], "Gaming Mode starts without a page");
}

/// The game is in the guide twice, as "Return to" and as a running app: down must not jump from one to the other.
#[test]
fn a_running_game_does_not_hold_the_guide_at_its_top() {
    let mut b = Bench::new(1920, 1080, 6);
    b.ui.controller = true;
    b.ui.games[1].dir = Some(r"C:\Games\One".into());
    let win = |h, exe: &str| system::Win { hwnd: h, title: "W".into(), exe: exe.into() };
    b.ui.windows = vec![win(9, r"C:\Games\One\game.exe"), win(8, r"C:\other.exe")];
    b.ui.guide_open = true;
    b.ui.open_guide();
    b.ui.draw_the_guide_for_test(&b.g);
    for _ in 0..12 { b.ui.button_pressed(Button::Go(Dir::Down), true); }
    assert_eq!(b.ui.guide.focus.as_ref().unwrap().1, Act::Power(PowerAct::Menu), "down leads to the last entry");
    let (seen, hits) = walk(&mut b, true);
    assert!(hits.iter().all(|h| seen.contains(h)));
    assert_eq!(hits.iter().collect::<HashSet<_>>().len(), hits.len(), "two entries with one name");
}

/// Tiles and buttons stay clear of the taskbar, at every size of screen and interface.
#[test]
fn discover_leaves_room_for_the_taskbar() {
    for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440), (5120, 1440), (1280, 1024)] { for scale in SCALES { for bar in [0, 1] {
        let mut b = Bench::new(w, h, 14);
        (b.ui.s.scale, b.ui.s.bar) = (scale, bar);
        b.ui.s.place = Some(crate::weather::Place { city: "Llanfairpwllgwyngyll".into(), region: String::new(), country: String::new(), lat: 1.0, lon: 1.0 });
        b.draw();
        let floor = if bar == 1 { b.ui.dock.y } else { b.ui.height - 80.0 * (b.ui.height / 1080.0).min(1.0) };
        let hits: Vec<_> = b.ui.view.hits.iter().filter(|h| h.sec != taskbar::SEC_BAR && h.sec != STAR).cloned().collect();
        for (i, a) in hits.iter().enumerate() {
            assert!(!a.page || a.r.bottom() <= floor, "{w}x{h} {scale} {bar}: {:?} {:?} below {floor}", a.act, a.r);
            for o in &hits[i + 1..] { let r = a.r.cut(o.r); assert!(r.w < 1.0 || r.h < 1.0, "{w}x{h} {scale}: {:?} over {:?}", a.act, o.act) }
        }
    } } }
}
