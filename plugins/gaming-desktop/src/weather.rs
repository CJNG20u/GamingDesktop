//! The weather of one chosen city, from Open-Meteo (no key, no account). Only what is typed in the city search and the place of
//! the chosen city are sent. The free service is for non-commercial use and asks for a visible credit with a link; to use another
//! service, only this file has to change.
use crate::{art, stores::encode};
use serde_json::{Value, json};
use winrust_common::reg;

pub const CREDIT: &str = "https://open-meteo.com/";

#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub city: String, /// The state or province; may be empty.
    pub region: String, pub country: String, pub lat: f64, pub lon: f64 }

impl Place {
    pub fn name(&self) -> String { [&self.city, &self.region].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ") }
    pub fn to_json(&self) -> Value { json!({"city": self.city, "region": self.region, "country": self.country, "lat": self.lat, "lon": self.lon}) }
    pub fn from_json(v: &Value) -> Option<Place> {
        let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (lat, lon) = (v["lat"].as_f64()?, v["lon"].as_f64()?);
        (!t("city").is_empty() && lat.abs() <= 90.0 && lon.abs() <= 180.0).then(|| Place { city: t("city"), region: t("region"), country: t("country"), lat, lon })
    }
}

/// Celsius, and the World Meteorological Organization's number for the kind of weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now { pub celsius: f32, pub code: u8, pub day: bool }

impl Now {
    pub fn degrees(&self, fahrenheit: bool) -> String { let t = if fahrenheit { self.celsius * 1.8 + 32.0 } else { self.celsius }; format!("{}°{}", t.round() as i32, if fahrenheit { 'F' } else { 'C' }) }
    /// A sign of Windows' icon font, and a word.
    pub fn look(&self) -> (char, &'static str) {
        match self.code {
            0 | 1 => (if self.day { '\u{e706}' } else { '\u{e708}' }, if self.day { "Sunny" } else { "Clear" }),
            2 => ('\u{e753}', "Partly cloudy"),
            3 => ('\u{e753}', "Cloudy"),
            45 | 48 => ('\u{e753}', "Fog"),
            51..=57 => ('\u{eb42}', "Drizzle"),
            61..=67 | 80..=82 => ('\u{eb42}', "Rain"),
            71..=77 | 85 | 86 => ('\u{2744}', "Snow"),
            95..=99 => ('\u{e945}', "Storm"),
            _ => ('\u{e753}', "Weather"),
        }
    }
}

/// Whether this Windows measures the American way.
pub fn american() -> bool { reg::get_text(r"HKCU\Control Panel\International", "iMeasure").is_some_and(|m| m == "1") }

fn get(url: &str) -> Option<Value> { serde_json::from_slice(&art::fetch(url)?).ok() }

/// Goes to the internet: never on the window's thread. None = nobody answered.
pub fn now(p: &Place) -> Option<Now> {
    // two decimals are about a kilometre: enough for a city
    read(&get(&format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code,is_day", p.lat, p.lon))?)
}

fn read(v: &Value) -> Option<Now> {
    let c = &v["current"];
    Some(Now { celsius: c["temperature_2m"].as_f64()? as f32, code: c["weather_code"].as_u64()? as u8, day: c["is_day"] != 0 })
}

/// "Miami", "Miami, FL", "miami fl", "Paris, France". Goes to the internet. None = nobody answered.
pub fn find(typed: &str) -> Option<Vec<Place>> {
    let ask = |city: &str| Some(places(&get(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=50&language=en&format=json", encode(city)))?));
    let typed = typed.trim();
    let mut found = vec![];
    if let Some((city, region)) = typed.split_once(',').or_else(|| typed.rsplit_once(' ')) {
        found = ask(city.trim())?;
        found.retain(|p| lies_in(p, region.trim()));
    }
    // no such state: rather every city of the name than nothing
    if found.is_empty() || !typed.contains(',') { for p in ask(typed.split(',').next()?.trim())? { if !found.contains(&p) { found.push(p) } } }
    found.truncate(8);
    Some(found)
}

fn places(v: &Value) -> Vec<Place> {
    v["results"].as_array().into_iter().flatten().filter_map(|r| {
        let t = |k: &str| r[k].as_str().unwrap_or("").to_string();
        Some(Place { city: r["name"].as_str()?.into(), region: t("admin1"), country: t("country"), lat: r["latitude"].as_f64()?, lon: r["longitude"].as_f64()? })
    }).collect()
}

const STATES: &str = "AL Alabama,AK Alaska,AZ Arizona,AR Arkansas,CA California,CO Colorado,CT Connecticut,DE Delaware,DC District of Columbia,FL Florida,GA Georgia,HI Hawaii,ID Idaho,IL Illinois,IN Indiana,IA Iowa,KS Kansas,KY Kentucky,LA Louisiana,ME Maine,MD Maryland,MA Massachusetts,MI Michigan,MN Minnesota,MS Mississippi,MO Missouri,MT Montana,NE Nebraska,NV Nevada,NH New Hampshire,NJ New Jersey,NM New Mexico,NY New York,NC North Carolina,ND North Dakota,OH Ohio,OK Oklahoma,OR Oregon,PA Pennsylvania,RI Rhode Island,SC South Carolina,SD South Dakota,TN Tennessee,TX Texas,UT Utah,VT Vermont,VA Virginia,WA Washington,WV West Virginia,WI Wisconsin,WY Wyoming";

/// The state by its two letters or the start of its name, or the start of the country's.
fn lies_in(p: &Place, typed: &str) -> bool {
    let t = typed.to_lowercase();
    if t.is_empty() { return true }
    if let Some(s) = STATES.split(',').find(|s| s[..2].eq_ignore_ascii_case(&t)) { return p.region == s[3..] && p.country == "United States" }
    p.region.to_lowercase().starts_with(&t) || p.country.to_lowercase().starts_with(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(region: &str, country: &str) -> Place { Place { city: "Springfield".into(), region: region.into(), country: country.into(), lat: 1.0, lon: 2.0 } }

    #[test]
    fn a_state_is_known_by_letters_and_by_name() {
        let (mo, mt) = (place("Missouri", "United States"), place("Montana", "United States"));
        assert!(lies_in(&mo, "MO") && lies_in(&mo, "mo") && lies_in(&mo, "missouri") && lies_in(&mo, "United") && lies_in(&mo, ""));
        assert!(!lies_in(&mt, "MO") && !lies_in(&mo, "Texas"));
        assert!(lies_in(&place("Ontario", "Canada"), "ont") && !lies_in(&place("Missouri", "Elsewhere"), "MO"));
        assert_eq!(STATES.split(',').count(), 51);
    }

    #[test]
    fn answers_are_read_and_a_place_is_kept_whole() {
        let v = json!({"results": [{"name": "Miami", "admin1": "Florida", "country": "United States", "latitude": 25.77, "longitude": -80.19}, {"name": "No place"}]});
        let p = places(&v);
        assert_eq!((p.len(), p[0].name()), (1, "Miami, Florida".to_string()));
        assert_eq!(Place::from_json(&p[0].to_json()).as_ref(), Some(&p[0]));
        assert!(places(&json!({"generationtime_ms": 0.1})).is_empty());
        assert!(Place::from_json(&json!({"city": "x", "lat": 900, "lon": 0})).is_none() && Place::from_json(&Value::Null).is_none());
        let n = read(&json!({"current": {"temperature_2m": -0.4, "weather_code": 0, "is_day": 0}})).unwrap();
        assert_eq!((n.degrees(false), n.degrees(true), n.look().1), ("0°C".into(), "31°F".into(), "Clear"));
        assert!(read(&json!({"error": true})).is_none());
    }

    #[test]
    #[ignore = "asks the internet"]
    fn the_real_service_answers() {
        for (typed, region) in [("Springfield, MO", "Missouri"), ("springfield mo", "Missouri"), ("new york ny", "New York"), ("Miami, Florida", "Florida"), ("Toronto, Ontario", "Ontario"), ("Kansas City", "Missouri")] {
            let p = find(typed).unwrap();
            assert_eq!(p[0].region, region, "{typed}: {p:?}");
        }
        assert!(find("zzqqxx").unwrap().is_empty());
        println!("{:?}", now(&find("Miami, FL").unwrap()[0]).unwrap());
    }
}
