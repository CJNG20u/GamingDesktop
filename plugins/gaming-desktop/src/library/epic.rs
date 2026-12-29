//! Epic Games: one JSON manifest per installed game, and the launcher's catalogue cache with the addresses of the pictures.
use crate::model::*;
use serde_json::Value;
use std::{collections::HashMap, fs, path::PathBuf};

pub fn games() -> Vec<Game> {
    let data = PathBuf::from(winrust_common::launch::program_data_dir()).join(r"Epic\EpicGamesLauncher\Data");
    let items: Vec<Value> = fs::read_dir(data.join("Manifests")).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok()).collect();
    if items.is_empty() { return vec![] }
    let art = fs::read(data.join(r"Catalog\catcache.bin")).ok().and_then(|b| serde_json::from_slice(&base64(&b)?).ok()).map(|v| pictures(&v)).unwrap_or_default();
    items.iter().filter_map(|i| game(i, &art)).collect()
}

fn game(i: &Value, art: &HashMap<String, (Option<String>, Option<String>)>) -> Option<Game> {
    let s = |k: &str| i[k].as_str().filter(|s| !s.is_empty());
    let app = s("AppName")?;
    // an add-on names the game it belongs to; the launcher lists Unreal's own tools here as well
    if s("MainGameAppName").is_some_and(|m| m != app) || i["bIsIncompleteInstall"] == true || i["bIsApplication"] == false { return None }
    if i["AppCategories"].as_array().is_some_and(|c| !c.is_empty() && !c.iter().any(|c| c == "games")) { return None }
    let dir = PathBuf::from(s("InstallLocation")?);
    let exe = dir.join(s("LaunchExecutable").unwrap_or_default());
    let item = s("CatalogItemId").unwrap_or_default();
    let target = match (s("CatalogNamespace"), item) { (Some(ns), item) if !item.is_empty() => format!("{ns}%3A{item}%3A{app}"), _ => app.to_string() };
    let (tall, wide) = art.get(item).cloned().unwrap_or_default();
    let ico = icon(&exe).icon;
    Some(Game {
        id: format!("epic:{app}"), name: s("DisplayName").unwrap_or(app).into(), platform: Platform::Epic, installed: dir.is_dir(), dir: Some(dir), size: i["InstallSize"].as_u64().unwrap_or(0),
        last_played: 0, minutes: 0,
        cover: Art { files: vec![], url: tall, icon: ico.clone() }, wide: Art { files: vec![], url: wide.clone(), icon: ico.clone() }, hero: Art { files: vec![], url: wide, icon: ico },
        launch: Launch::Open(format!("com.epicgames.launcher://apps/{target}?action=launch&silent=true")),
        manage: Some(Launch::Open("com.epicgames.launcher://library".into())),
    })
}

/// Catalogue item id -> (tall cover, wide picture).
fn pictures(v: &Value) -> HashMap<String, (Option<String>, Option<String>)> {
    v.as_array().into_iter().flatten().filter_map(|i| {
        let of = |kind: &str| i["keyImages"].as_array()?.iter().find(|k| k["type"] == kind)?["url"].as_str().filter(|u| u.starts_with("https://")).map(str::to_string);
        Some((i["id"].as_str()?.to_string(), (of("DieselGameBoxTall"), of("DieselGameBox"))))
    }).collect()
}

fn base64(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for &c in b {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, b'=' | b'\r' | b'\n' => continue, _ => return None };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8) }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_manifest_becomes_a_game_and_add_ons_do_not() {
        let cat = json!([{"id": "item1", "keyImages": [{"type": "DieselGameBoxTall", "url": "https://cdn/x.jpg"}, {"type": "DieselGameBox", "url": "file:///c:/x"}]}]);
        let m = json!({"AppName": "Sugar", "DisplayName": "Rocket League", "InstallLocation": "C:\\Epic\\rl", "LaunchExecutable": "Binaries/rl.exe", "CatalogNamespace": "ns", "CatalogItemId": "item1", "InstallSize": 7, "bIsApplication": true, "AppCategories": ["public", "games"], "MainGameAppName": "Sugar"});
        let g = game(&m, &pictures(&cat)).unwrap();
        assert_eq!(g.launch, Launch::Open("com.epicgames.launcher://apps/ns%3Aitem1%3ASugar?action=launch&silent=true".into()));
        assert_eq!((g.name.as_str(), g.size, g.cover.url.as_deref(), g.hero.url), ("Rocket League", 7, Some("https://cdn/x.jpg"), None));
        let mut addon = m.clone();
        addon["AppName"] = json!("SugarExtra");
        assert!(game(&addon, &HashMap::new()).is_none());
        let mut tool = m;
        tool["AppCategories"] = json!(["plugins"]);
        assert!(game(&tool, &HashMap::new()).is_none());
        assert!(game(&json!({}), &HashMap::new()).is_none());
    }

    #[test]
    fn base64_reads_what_the_launcher_writes() {
        assert_eq!(base64(b"SGVsbG8sIFdvcmxkIQ==").unwrap(), b"Hello, World!");
        assert!(base64(b"not*base64").is_none());
    }
}
