//! Games to get: the public searches of Steam and of the Xbox app, for the launchers this PC has. Nothing is bought or
//! installed from here: a press opens the game in its own launcher, which knows the account.
use crate::{art, library, model::*};
use serde_json::Value;
use std::path::Path;
use winrust_common::reg;

#[derive(Clone, Debug, PartialEq)]
pub struct Offer { /// As a game of the library is called: `steam:<app id>`, or `store:<product id>`.
    pub id: String, pub name: String, pub platform: Platform, pub price: String, /// In the account's library: its launcher installs it at once.
    pub owned: bool, pub cover: Art, pub open: Launch }

/// One launcher's answer to one search. None = it could not be asked.
#[derive(Clone, Debug)]
pub struct Answer { pub query: String, pub platform: Platform, pub offers: Option<Vec<Offer>> }

/// The launchers on this PC whose shops can be searched.
pub fn launchers() -> Vec<Platform> {
    let mut v = vec![];
    if library::steam_root().is_some() { v.push(Platform::Steam) }
    if reg::exists(r"HKCU\Software\Classes\msxbox", None) { v.push(Platform::Xbox) }
    v
}

/// Goes to the internet: never on the window's thread.
pub fn search(platform: Platform, query: &str) -> Answer {
    let geo = reg::get_text(r"HKCU\Control Panel\International\Geo", "Name").filter(|g| g.len() == 2 && g.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or("US".into());
    let q = encode(query);
    let get = |url: String| art::fetch(&url).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let offers = match platform {
        Platform::Steam => library::steam_root().and_then(|root| {
            let found = get(format!("https://store.steampowered.com/api/storesearch/?term={q}&l=english&cc={geo}"))?;
            let ids: Vec<Value> = found["items"].as_array().into_iter().flatten().map(|i| serde_json::json!({"appid": i["id"]})).collect();
            let ask = serde_json::json!({"ids": ids, "context": {"language": "english", "country_code": geo}, "data_request": {"include_assets": true}});
            let details = if ids.is_empty() { None } else { get(format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", encode(&ask.to_string()))) };
            Some(steam(&found, &details.unwrap_or_default(), &root))
        }),
        Platform::Xbox => get(format!("https://storeedgefd.dsx.mp.microsoft.com/v9.0/search?query={q}&market={geo}&locale=en-US&deviceFamily=Windows.Desktop&mediaType=games")).map(|v| xbox(&v)),
        _ => None,
    };
    Answer { query: query.into(), platform, offers: offers.map(|o| sorted(o, query)) }
}

pub fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// `details` = what kind each one is and where its cover lies. Without them every find counts as a game.
fn steam(v: &Value, details: &Value, root: &Path) -> Vec<Offer> {
    const PICTURES: &str = "https://shared.fastly.steamstatic.com/store_item_assets/";
    v["items"].as_array().into_iter().flatten().filter_map(|i| {
        let id = i["id"].as_u64()?;
        if i["type"] != "app" || i["platforms"]["windows"] == false { return None }
        let more = details["response"]["store_items"].as_array().and_then(|d| d.iter().find(|d| d["appid"] == i["id"]));
        if more.is_some_and(|m| m["type"].as_u64().unwrap_or(0) > 1) { return None } // 0 = a game, 1 = a demo, then add-ons, music, programs
        if more.and_then(|m| m["content_descriptorids"].as_array()).is_some_and(|d| d.iter().any(|d| d == 3)) { return None } // Steam's mark for adults only
        let yes = |n: &str| more.is_some_and(|m| m[n] == true);
        let cover = more.and_then(|m| Some(m["assets"]["asset_url_format"].as_str()?.replace("${FILENAME}", m["assets"]["library_capsule"].as_str()?)));
        // Steam keeps a folder of pictures for everything in the account's library
        let owned = root.join(r"appcache\librarycache").join(id.to_string()).is_dir();
        let price = i["price"]["final"].as_u64().map(|p| match i["price"]["currency"].as_str() { Some("USD") => format!("${}.{:02}", p / 100, p % 100), c => format!("{}.{:02} {}", p / 100, p % 100, c.unwrap_or("")) });
        Some(Offer {
            id: format!("steam:{id}"), name: i["name"].as_str()?.into(), platform: Platform::Steam, price: price.unwrap_or_else(|| if yes("is_coming_soon") { "Coming soon" } else if yes("is_free") { "Free" } else { "" }.into()), owned,
            cover: Art { url: Some(cover.map_or_else(|| format!("{PICTURES}steam/apps/{id}/library_600x900.jpg"), |c| format!("{PICTURES}{c}"))), ..Default::default() },
            open: Launch::Exe { path: root.join("steam.exe"), args: vec![format!("steam://{}/{id}", if owned { "install" } else { "store" })] },
        })
    }).collect()
}

fn xbox(v: &Value) -> Vec<Offer> {
    v["Payload"]["SearchResults"].as_array().into_iter().flatten().filter_map(|i| {
        let id = i["ProductId"].as_str().filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))?;
        if i["ProductFamilyName"] != "Games" { return None }
        let picture = |kind: &str| i["Images"].as_array()?.iter().find(|p| p["ImageType"] == kind)?["Url"].as_str();
        let price = match i["DisplayPrice"].as_str().unwrap_or("") { "Included" => "Game Pass", p => p }.to_string();
        Some(Offer {
            id: format!("store:{id}"), name: i["Title"].as_str()?.into(), platform: Platform::Xbox, price, owned: false,
            cover: Art { url: picture("Poster").or_else(|| picture("BoxArt")).map(|u| format!("{u}?w=400&h=600")), ..Default::default() },
            open: Launch::Open(format!("msxbox://game/?productId={id}")),
        })
    }).collect()
}

/// Letters and digits only: "Halo® Infinite" is "halo infinite".
pub fn plain(name: &str) -> String { name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }

/// The shops also answer with advertisements, music and add-ons. The very game that was typed comes first.
fn sorted(mut v: Vec<Offer>, query: &str) -> Vec<Offer> {
    const EXTRAS: [&str; 12] = ["soundtrack", "ost", "artbook", "dlc", "add on", "add ons", "pack", "expansion", "season pass", "upgrade", "credits", "points"];
    let q = plain(query);
    let extra = |name: &str| { let n = format!(" {} ", plain(name)); EXTRAS.iter().any(|e| n.contains(&format!(" {e} ")) && !q.contains(e)) };
    v.retain(|o| matches(&o.name, query) && !extra(&o.name));
    v.sort_by_key(|o| (plain(&o.name) != q, !o.owned));
    v.truncate(12);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_answers_become_offers() {
        let v = serde_json::json!({"items": [
            {"type": "app", "id": 2, "name": "Hades II", "price": {"currency": "USD", "final": 1799}, "platforms": {"windows": true}},
            {"type": "app", "id": 1, "name": "Hades", "price": {"currency": "EUR", "final": 605}, "platforms": {"windows": true}},
            {"type": "app", "id": 3, "name": "Hades Original Soundtrack", "platforms": {"windows": true}},
            {"type": "app", "id": 4, "name": "Hades for Mac", "platforms": {"windows": false}},
            {"type": "app", "id": 5, "name": "Something else", "platforms": {"windows": true}},
            {"type": "app", "id": 6, "name": "Hades VIP", "platforms": {"windows": true}},
            {"type": "app", "id": 8, "name": "Hades 18+", "platforms": {"windows": true}},
            {"type": "app", "id": 7, "name": "Hades Free", "platforms": {"windows": true}}]});
        let d = std::env::temp_dir().join(format!("gaming-desktop-stores-{}", std::process::id()));
        std::fs::create_dir_all(d.join(r"appcache\librarycache\2")).unwrap();
        let more = serde_json::json!({"response": {"store_items": [{"appid": 2, "type": 0, "assets": {"asset_url_format": "steam/apps/2/${FILENAME}?t=9", "library_capsule": "ab/c.jpg"}}, {"appid": 6, "type": 4}, {"appid": 8, "type": 0, "content_descriptorids": [1, 3]}, {"appid": 7, "type": 0, "is_free": true}]}});
        let o = sorted(steam(&v, &more, &d), "hades");
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(o.iter().map(|o| (o.name.as_str(), o.price.as_str(), o.owned)).collect::<Vec<_>>(), [("Hades", "6.05 EUR", false), ("Hades II", "$17.99", true), ("Hades Free", "Free", false)]);
        assert_eq!(o[1].cover.url.as_deref(), Some("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2/ab/c.jpg?t=9"));
        let link = |o: &Offer| match &o.open { Launch::Exe { args, .. } => args[0].clone(), _ => String::new() };
        assert_eq!([link(&o[0]), link(&o[1])], ["steam://store/1", "steam://install/2"], "only a game of the account is installed at once");
        assert!(steam(&Value::Null, &Value::Null, &d).is_empty());
    }

    #[test]
    fn xbox_answers_become_offers() {
        let game = |id: &str, name: &str, price: &str| serde_json::json!({"ProductId": id, "Title": name, "DisplayPrice": price, "ProductFamilyName": "Games", "Images": [{"ImageType": "BoxArt", "Url": "https://b"}, {"ImageType": "Poster", "Url": "https://p"}]});
        let v = serde_json::json!({"Payload": {"SearchResults": [game("9A", "Forza Horizon 5 Welcome Pack", "$4.99"), game("9B&x=1", "Forza", "Free"), game("9C", "Forza Horizon 5", "Included")]}});
        let o = sorted(xbox(&v), "forza");
        assert_eq!(o.len(), 1, "no add-ons, and no id that would change the link");
        assert_eq!((o[0].price.as_str(), o[0].cover.url.as_deref(), &o[0].open), ("Game Pass", Some("https://p?w=400&h=600"), &Launch::Open("msxbox://game/?productId=9C".into())));
    }

    #[test]
    fn what_is_typed_cannot_change_the_address() {
        assert_eq!(encode("a&b=ü "), "a%26b%3D%C3%BC%20");
        assert_eq!(plain("Halo® Infinite!"), "halo infinite");
    }
}
