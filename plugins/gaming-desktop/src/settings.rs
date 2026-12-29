//! What is kept between starts: `%LOCALAPPDATA%\GamingDesktop\gaming\settings.json`. Written to a new file and renamed over
//! the old one, so a power cut leaves one of the two whole.
use crate::{model::now, weather::{self, Place}};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq)]
pub struct Manual { pub name: String, pub path: String, pub game: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub favorites: Vec<String>,
    /// Game id -> when it was last started from here.
    pub launched: BTreeMap<String, u64>,
    pub manual: Vec<Manual>,
    /// What Gaming Mode closes, by the names in `closer::APPS`.
    pub close_apps: Vec<String>,
    /// What it does not pause, by the names in `boost::GROUPS`.
    pub keep_services: Vec<String>,
    /// WinRust's desktop is stopped while Gaming Desktop covers it.
    pub rest_desktop: bool,
    /// The city of the weather.
    pub place: Option<Place>,
    pub fahrenheit: bool,
    pub scale: f32,
    pub hide_bar: bool,
    pub animations: bool,
    pub download_art: bool,
    /// Index into `HOTKEYS`.
    pub hotkey: usize,
    pub guide_button: bool,
    pub guide_over_games: bool,
    pub installed_only: bool,
    pub sort: usize,
}

/// The keyboard way into the guide: name, modifiers (Alt 1, Ctrl 2, Shift 4) and key. The first is the default, the last is off.
pub const HOTKEYS: [(&str, u32, u32); 5] = [("Ctrl + Alt + G", 3, 0x47), ("Ctrl + Alt + Home", 3, 0x24), ("Ctrl + Shift + F1", 6, 0x70), ("Ctrl + Alt + Space", 3, 0x20), ("Off", 0, 0)];
pub const SCALES: [f32; 5] = [0.8, 0.9, 1.0, 1.15, 1.3];
pub const SORTS: [&str; 3] = ["Recently played", "Name", "Size"];

impl Default for Settings {
    fn default() -> Self {
        Settings { favorites: vec![], launched: BTreeMap::new(), manual: vec![], close_apps: vec![], keep_services: vec![], rest_desktop: true, place: None, fahrenheit: weather::american(), scale: 1.0, hide_bar: true, animations: true, download_art: true, hotkey: 0, guide_button: true, guide_over_games: false, installed_only: true, sort: 0 }
    }
}

pub fn dir() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| std::env::temp_dir().into())).join(r"GamingDesktop\gaming") }
pub fn file() -> PathBuf { dir().join("settings.json") }

impl Settings {
    pub fn load(file: &Path) -> Settings {
        let Ok(text) = fs::read_to_string(file) else { return Settings::default() };
        match serde_json::from_str::<Value>(&text) {
            Ok(v) => Settings::from_json(&v),
            // kept for a person to look at: saving would otherwise write the defaults over the favourites
            Err(_) => { let _ = fs::rename(file, file.with_extension(format!("bad-{}", now()))); Settings::default() }
        }
    }

    fn from_json(v: &Value) -> Settings {
        let d = Settings::default();
        let flag = |k: &str, or: bool| v[k].as_bool().unwrap_or(or);
        let pick = |k: &str, max: usize| v[k].as_u64().map_or(0, |n| n as usize).min(max - 1);
        let text = |v: &Value| v.as_str().map(str::to_string);
        Settings {
            favorites: v["favorites"].as_array().map(|a| a.iter().filter_map(text).collect()).unwrap_or_default(),
            launched: v["launched"].as_object().map(|o| o.iter().filter_map(|(k, t)| Some((k.clone(), t.as_u64()?))).collect()).unwrap_or_default(),
            manual: v["manual"].as_array().map(|a| a.iter().filter_map(|m| Some(Manual { name: text(&m["name"])?, path: text(&m["path"])?, game: m["game"].as_bool()? })).collect()).unwrap_or_default(),
            rest_desktop: flag("rest_desktop", d.rest_desktop),
            place: Place::from_json(&v["place"]),
            fahrenheit: flag("fahrenheit", d.fahrenheit),
            keep_services: v["keep_services"].as_array().map(|a| a.iter().filter_map(text).collect()).unwrap_or_default(),
            close_apps: v["close_apps"].as_array().map(|a| a.iter().filter_map(text).collect()).unwrap_or_default(),
            scale: v["scale"].as_f64().map_or(1.0, |s| s as f32).clamp(SCALES[0], SCALES[4]),
            hide_bar: flag("auto_hide_bar", d.hide_bar), // a new name: "hide_bar" was saved as off before this was the default
            animations: flag("animations", d.animations),
            download_art: flag("download_art", d.download_art),
            hotkey: pick("hotkey", HOTKEYS.len()),
            guide_button: flag("guide_button", d.guide_button),
            guide_over_games: flag("guide_over_games", d.guide_over_games),
            installed_only: flag("installed_only", d.installed_only),
            sort: pick("sort", SORTS.len()),
        }
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let v = json!({
            "favorites": self.favorites, "launched": self.launched,
            "manual": self.manual.iter().map(|m| json!({"name": m.name, "path": m.path, "game": m.game})).collect::<Vec<_>>(),
            "close_apps": self.close_apps, "keep_services": self.keep_services, "rest_desktop": self.rest_desktop, "place": self.place.as_ref().map(Place::to_json), "fahrenheit": self.fahrenheit, "scale": self.scale, "auto_hide_bar": self.hide_bar, "animations": self.animations, "download_art": self.download_art, "hotkey": self.hotkey,
            "guide_button": self.guide_button, "guide_over_games": self.guide_over_games, "installed_only": self.installed_only, "sort": self.sort,
        });
        if let Some(d) = file.parent() { fs::create_dir_all(d)? }
        let new = file.with_extension("new");
        fs::write(&new, serde_json::to_string_pretty(&v)?)?;
        fs::rename(&new, file)
    }

    pub fn is_favorite(&self, id: &str) -> bool { self.favorites.iter().any(|f| f == id) }
    pub fn toggle_favorite(&mut self, id: &str) {
        if self.is_favorite(id) { self.favorites.retain(|f| f != id) } else { self.favorites.push(id.into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were_and_a_broken_file_is_kept() {
        let d = std::env::temp_dir().join(format!("gaming-desktop-settings-{}", std::process::id()));
        let f = d.join("settings.json");
        let mut s = Settings { close_apps: vec!["Slack".into()], keep_services: vec!["Printing".into()], rest_desktop: false, place: Some(Place { city: "Miami".into(), region: "Florida".into(), country: "United States".into(), lat: 25.77427, lon: -80.19366 }), fahrenheit: !weather::american(), scale: 1.15, hotkey: 2, sort: 1, hide_bar: false, installed_only: false, ..Default::default() };
        s.toggle_favorite("steam:730");
        s.launched.insert("steam:730".into(), 42);
        s.manual.push(Manual { name: "Ünicode \"game\"".into(), path: r"C:\Games\a b.exe".into(), game: true });
        s.save(&f).unwrap();
        s.save(&f).unwrap(); // over an existing file too
        assert_eq!(Settings::load(&f), s);
        s.toggle_favorite("steam:730");
        assert!(!s.is_favorite("steam:730"));

        fs::write(&f, "{ not json").unwrap();
        assert_eq!(Settings::load(&f), Settings::default());
        assert!(fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("bad-")));
        fs::write(&f, r#"{"hotkey": 99, "scale": 50, "manual": [{"name": 3}], "favorites": "x"}"#).unwrap();
        let odd = Settings::load(&f);
        assert_eq!((odd.hotkey, odd.scale, odd.manual.len(), odd.favorites.len()), (HOTKEYS.len() - 1, 1.3, 0, 0));
        fs::remove_dir_all(&d).unwrap();
    }
}
