//! Steam: `libraryfolders.vdf` names the libraries, each `appmanifest_*.acf` an installed game. Played games that are not
//! installed come from the account's `localconfig.vdf`, their names from Steam's own cache.
use super::vdf::{self, Node};
use crate::model::*;
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}};
use winrust_common::reg;

pub fn root() -> Option<PathBuf> {
    [(r"HKCU\Software\Valve\Steam", "SteamPath"), (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath")].into_iter()
        .filter_map(|(k, v)| reg::get_text(k, v)).map(|p| PathBuf::from(p.replace('/', "\\"))).find(|p| p.join("steam.exe").is_file())
}

fn read(p: &Path) -> Node { vdf::parse(&fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()) }

pub fn games() -> Vec<Game> { root().map(|r| games_in(&r)).unwrap_or_default() }

fn games_in(root: &Path) -> Vec<Game> {
    let folders = read(&root.join(r"steamapps\libraryfolders.vdf"));
    let mut libraries: Vec<PathBuf> = folders.get("libraryfolders").map(|f| f.entries().iter().filter_map(|(_, l)| l.text("path").map(PathBuf::from)).collect()).unwrap_or_default();
    if libraries.is_empty() { libraries.push(root.into()) }

    let mut found: HashMap<u32, Game> = HashMap::new();
    for lib in &libraries {
        let apps = lib.join("steamapps");
        for f in fs::read_dir(&apps).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().to_lowercase();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) { continue }
            let doc = read(&f.path());
            let Some(m) = doc.get("AppState") else { continue };
            let (id, state) = (m.number("appid") as u32, m.number("StateFlags"));
            // bit 4 = fully installed (an update may be waiting beside it); anything else is a download that never finished
            if id == 0 || state & 4 == 0 { continue }
            let dir = apps.join("common").join(m.text("installdir").unwrap_or_default());
            found.insert(id, game(root, id, m.text("name").unwrap_or_default().into(), Some((dir, m.number("SizeOnDisk"))), m.number("LastPlayed")));
        }
    }

    let played = played(root);
    let wanted: HashSet<u32> = found.keys().chain(played.keys()).copied().collect();
    let names = vdf::app_names(&fs::read(root.join(r"appcache\appinfo.vdf")).unwrap_or_default(), &wanted);
    // Steam's runtimes and tools have manifests too; without the cache only the best known one can be told
    found.retain(|id, _| names.get(id).map_or(*id != 228_980, |(_, kind)| matches!(kind.as_str(), "game" | "demo" | "beta" | "")));
    for (id, (last, minutes)) in played {
        if let Some(g) = found.get_mut(&id) { g.last_played = g.last_played.max(last); g.minutes = minutes; continue }
        if let Some((name, kind)) = names.get(&id) && kind == "game" {
            let mut g = game(root, id, name.clone(), None, last);
            g.minutes = minutes;
            found.insert(id, g);
        }
    }
    found.into_values().collect()
}

/// App id -> (last played, minutes) over the accounts used on this PC.
fn played(root: &Path) -> HashMap<u32, (u64, u64)> {
    let mut out: HashMap<u32, (u64, u64)> = HashMap::new();
    for user in fs::read_dir(root.join("userdata")).into_iter().flatten().flatten() {
        let doc = read(&user.path().join(r"config\localconfig.vdf"));
        let Some(apps) = doc.at(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]) else { continue };
        for (id, a) in apps.entries() {
            let (Ok(id), last, min) = (id.parse(), a.number("LastPlayed"), a.number("Playtime")) else { continue };
            if last == 0 && min == 0 { continue }
            let e = out.entry(id).or_default();
            *e = (e.0.max(last), e.1.max(min));
        }
    }
    out
}

fn game(root: &Path, id: u32, name: String, installed: Option<(PathBuf, u64)>, last_played: u64) -> Game {
    let steam = |what: String| Launch::Exe { path: root.join("steam.exe"), args: vec![what] };
    let art = pictures(&root.join(r"appcache\librarycache").join(id.to_string()));
    let pick = |names: &[&str]| names.iter().flat_map(|n| art.iter().filter(move |p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n)))).cloned().collect::<Vec<_>>();
    let url = |n: &str| Some(format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/{n}"));
    let is = installed.is_some();
    let (dir, size) = installed.map_or((None, 0), |(d, s)| (Some(d), s));
    Game {
        id: format!("steam:{id}"), name, platform: Platform::Steam, installed: is, dir, size, last_played, minutes: 0,
        cover: Art { files: pick(&["library_600x900.jpg", "library_capsule.jpg"]), url: url("library_600x900.jpg"), icon: None },
        wide: Art { files: pick(&["library_header.jpg", "header.jpg"]), url: url("header.jpg"), icon: None },
        hero: Art { files: pick(&["library_hero.jpg"]), url: url("library_hero.jpg"), icon: None },
        launch: steam(format!("steam://{}/{id}", if is { "rungameid" } else { "install" })),
        manage: Some(steam(format!("steam://nav/games/details/{id}"))),
    }
}

/// The cached pictures of an app: beside each other in older clients, each in a folder named by its hash in newer ones.
fn pictures(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { found.extend(fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path())) } else { found.push(p) }
    }
    let time = |p: &PathBuf| p.metadata().and_then(|m| m.modified()).ok();
    found.sort_by_key(|p| std::cmp::Reverse(time(p))); // the store changed a picture: the newest is the current one
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_games_in_every_library_and_leaves_tools_and_broken_downloads_out() {
        let d = std::env::temp_dir().join(format!("gaming-desktop-steam-{}", std::process::id()));
        let (root, second) = (d.join("Steam"), d.join("Second library"));
        let put = |p: PathBuf, t: &str| { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap() };
        let acf = |id: u32, name: &str, flags: u32| format!("\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"StateFlags\" \"{flags}\" \"installdir\" \"{name}\" \"SizeOnDisk\" \"1000\" \"LastPlayed\" \"5\" }}");
        put(root.join(r"steamapps\libraryfolders.vdf"), &format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}", root.display().to_string().replace('\\', "\\\\"), second.display().to_string().replace('\\', "\\\\")));
        put(root.join(r"steamapps\appmanifest_10.acf"), &acf(10, "One", 4));
        put(root.join(r"steamapps\appmanifest_228980.acf"), &acf(228_980, "Steamworks Common Redistributables", 4));
        put(root.join(r"steamapps\appmanifest_11.acf"), &acf(11, "Half", 1026));
        put(second.join(r"steamapps\appmanifest_12.acf"), &acf(12, "Two", 6));
        put(root.join(r"userdata\1\config\localconfig.vdf"), "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"10\" { \"LastPlayed\" \"99\" \"Playtime\" \"61\" } } } } } }");
        put(root.join(r"appcache\librarycache\10\abc\library_capsule.jpg"), "x");
        let mut g = games_in(&root);
        g.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(g.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
        assert_eq!((g[0].last_played, g[0].minutes, g[0].size), (99, 61, 1000));
        assert!(g[0].cover.files[0].ends_with(r"abc\library_capsule.jpg") && g[1].dir.as_ref().unwrap().starts_with(&second));
        assert_eq!(g[0].launch, Launch::Exe { path: root.join("steam.exe"), args: vec!["steam://rungameid/10".into()] });
        fs::remove_dir_all(&d).unwrap();
    }
}
