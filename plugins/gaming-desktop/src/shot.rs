//! Without a window: the list of games, and any page drawn to a PNG with this PC's real library.
use crate::{art::{self, Loader}, gfx::*, library, model::Launch, settings::{self, Settings}, system, ui::{AppRow, Page, Ui, guide_size}};
use std::{io::Write, path::Path, time::{Duration, Instant}};

pub fn scan() -> i32 {
    let t = Instant::now();
    let games = library::scan(&Settings::load(&settings::file()));
    let mut out = std::io::stdout().lock();
    for g in &games {
        let launch = match &g.launch { Launch::Exe { path, args } => format!("{} {}", path.display(), args.join(" ")), Launch::App(a) => a.clone(), Launch::Open(o) => o.clone() };
        let _ = writeln!(out, "{}", serde_json::json!({"id": g.id, "name": g.name, "platform": g.platform.name(), "installed": g.installed, "size": g.size, "last_played": g.last_played, "minutes": g.minutes, "cover": g.cover.files.len(), "hero": g.hero.files.len(), "launch": launch}));
    }
    let _ = writeln!(out, "{} games in {} ms", games.len(), t.elapsed().as_millis());
    0
}

/// The Start menu's apps and the ones added by hand.
pub fn apps(s: &Settings) -> Vec<AppRow> {
    let mut v: Vec<AppRow> = s.manual.iter().filter(|m| !m.game).map(|m| AppRow { name: m.name.clone(), row: m.path.clone(), manual: true }).collect();
    let mut found: Vec<AppRow> = winrust_common::apps::load().into_iter().filter(|a| !winrust_common::apps::is_uninstall_entry(&a.name.to_lowercase())).map(|a| AppRow { name: a.name, row: a.row, manual: false }).collect();
    found.sort_by_key(|a| a.name.to_lowercase());
    found.dedup_by_key(|a| a.name.to_lowercase()); // the Start menu has some programs twice, for everyone and for this user
    v.extend(found);
    v
}

pub fn shot(args: &[String]) -> i32 {
    let [file, w, h, page, rest @ ..] = args else { return 2 };
    let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) else { return 2 };
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let mut s = Settings::load(&settings::file());
    s.animations = false;
    let mut ui = Ui::new(s, Loader::new(true, || {}));
    ui.games = library::scan(&ui.s);
    ui.scanned = true;
    ui.apps = apps(&ui.s);
    ui.windows = system::windows();
    ui.volume = system::volume();
    let (name, value) = page.split_once('=').unwrap_or((page, ""));
    let guide = name == "guide";
    ui.page = match name {
        "discover" | "guide" => Page::Discover,
        "library" => Page::Library,
        "apps" => Page::Apps,
        "settings" => Page::Settings,
        "updates" => { ui.updates.heard(crate::updates::look()); Page::Updates }
        "search" => { ui.query = value.into(); Page::Search }
        "game" => Page::Game(value.into()),
        _ => return 2,
    };
    let k = scale(w, h, ui.s.scale);
    let (w, h) = if guide { guide_size(k) } else { (w, h) };
    let made = Gfx::new().and_then(|g| {
        let surface = Surface::picture(&g, w, h)?;
        let start = Instant::now();
        let mut presses = rest.iter().map(String::as_str);
        loop {
            surface.frame(&g, k, |c| if guide { ui.draw_guide(c) } else { ui.draw(c, w as f32 / k, h as f32 / k) })?;
            if ui.moving() { continue }
            if ui.pictures_ready() || start.elapsed() > Duration::from_secs(25) {
                match presses.next() { Some(p) => { press(&mut ui, p, guide); continue } None => break }
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        art::save_png(Path::new(file), &surface.pixels()?)
    });
    match made { Ok(()) => 0, Err(e) => { eprintln!("{e}"); 1 } }
}

/// Controller presses after the page name: `down right a`.
fn press(ui: &mut Ui, what: &str, guide: bool) {
    use crate::{pad::Button, ui::nav::Dir};
    ui.controller = true;
    let b = match what { "up" => Button::Go(Dir::Up), "down" => Button::Go(Dir::Down), "left" => Button::Go(Dir::Left), "right" => Button::Go(Dir::Right), "a" => Button::A, "b" => Button::B, "y" => Button::Y, "next" => Button::Next, _ => return };
    ui.button_pressed(b, guide); // effects are not carried out: a picture must not start a game
}

/// Pixels for one unit of a 1920 x 1080 screen.
pub fn scale(w: u32, h: u32, own: f32) -> f32 { (w as f32 / 1920.0).min(h as f32 / 1080.0).max(0.5) * own }
