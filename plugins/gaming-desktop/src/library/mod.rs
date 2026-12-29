//! The games on this PC, asked from each platform's own records. A platform that is not installed simply adds nothing.
mod battlenet;
mod epic;
mod gog;
mod launchers;
pub use launchers::{Launcher, launchers};
mod steam;
pub use steam::root as steam_root;
pub mod vdf;
mod xbox;

use crate::{model::*, settings::Settings};
use std::path::{Path, PathBuf};
use winrust_common::reg;

/// Every game, most recently played first. Reads files and the registry for a while: never on the window's thread.
pub fn scan(s: &Settings) -> Vec<Game> {
    let found: Vec<Vec<Game>> = std::thread::scope(|t| {
        let jobs = [t.spawn(steam::games), t.spawn(battlenet::games), t.spawn(xbox::games), t.spawn(epic::games), t.spawn(gog::games)];
        // one platform with damaged records must not hide the others
        jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
    });
    let mut all: Vec<Game> = found.into_iter().flatten().collect();
    all.extend(s.manual.iter().filter(|m| m.game).map(manual));
    let mut seen = std::collections::HashSet::new();
    all.retain(|g| seen.insert(g.id.clone()));
    for g in &mut all { g.last_played = g.last_played.max(s.launched.get(&g.id).copied().unwrap_or(0)) }
    all.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    all
}

pub fn manual_id(path: &str) -> String { format!("manual:{}", path.to_lowercase()) }

pub fn manual(m: &crate::settings::Manual) -> Game {
    let path = PathBuf::from(&m.path);
    let direct = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    Game {
        id: manual_id(&m.path), name: m.name.clone(), platform: Platform::Manual, installed: path.is_file(), dir: path.parent().map(Path::to_path_buf), size: 0,
        last_played: 0, minutes: 0, cover: icon(&path), hero: icon(&path), wide: icon(&path),
        launch: if direct { Launch::Exe { path, args: vec![] } } else { Launch::Open(m.path.clone()) }, manage: None,
    }
}

/// The entries Windows lists under Installed apps, both 64 and 32 bit, for all users and for this one.
fn uninstall_entries() -> impl Iterator<Item = String> {
    [r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall"]
        .into_iter().flat_map(|root| reg::subkeys(root).into_iter().map(move |k| format!(r"{root}\{k}")))
}

/// The size of a folder, for platforms that do not record it.
fn folder_size(dir: &Path) -> u64 {
    let Ok(items) = std::fs::read_dir(dir) else { return 0 };
    items.flatten().map(|e| match e.file_type() {
        Ok(t) if t.is_dir() => folder_size(&e.path()), // a junction is not a dir here, so this cannot go round in circles
        Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
        _ => 0,
    }).sum()
}
