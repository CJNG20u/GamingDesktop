//! What the interface shows: one installed (or owned) game, where its pictures are and how its platform starts it.
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform { Steam, BattleNet, Xbox, Epic, Gog, Manual }

impl Platform {
    pub const ALL: [Platform; 6] = [Platform::Steam, Platform::BattleNet, Platform::Xbox, Platform::Epic, Platform::Gog, Platform::Manual];
    pub fn name(self) -> &'static str {
        match self {
            Platform::Steam => "Steam",
            Platform::BattleNet => "Battle.net",
            Platform::Xbox => "Xbox",
            Platform::Epic => "Epic Games",
            Platform::Gog => "GOG",
            Platform::Manual => "Added by you",
        }
    }
}

/// Always the platform's own way: its client, its protocol or its app id. Only games added by hand start as a bare file.
#[derive(Clone, Debug, PartialEq)]
pub enum Launch {
    Exe { path: PathBuf, args: Vec<String> },
    /// A Store or Xbox app id, started by Windows' activation manager.
    App(String),
    /// A registered protocol such as `com.epicgames.launcher://`, or a document.
    Open(String),
}

/// Where a picture comes from, best first: files on this PC, then a download (kept on disk), then the program's icon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Art { pub files: Vec<PathBuf>, pub url: Option<String>, pub icon: Option<String> }

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    /// `<platform>:<the platform's own id>`: the key of favourites and of the launch history.
    pub id: String,
    pub name: String,
    pub platform: Platform,
    pub installed: bool,
    pub dir: Option<PathBuf>,
    pub size: u64,
    /// Unix seconds, 0 = never.
    pub last_played: u64,
    pub minutes: u64,
    pub cover: Art,
    pub hero: Art,
    /// Lying, with the game's name on it.
    pub wide: Art,
    pub launch: Launch,
    /// Opens the game's page in its own client.
    pub manage: Option<Launch>,
}

/// The program's icon as a picture, when nothing better is known.
pub fn icon(path: &std::path::Path) -> Art { Art { icon: Some(path.display().to_string()), ..Default::default() } }

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

pub fn size_text(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let gb = bytes as f64 / GB;
    if gb >= 1000.0 { format!("{:.2} TB", gb / 1024.0) } else if gb >= 10.0 { format!("{gb:.0} GB") } else if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", gb * 1024.0) }
}

pub fn ago_text(then: u64, now: u64) -> String {
    if then == 0 { return "Not played yet".into() }
    let n = |v: u64, unit: &str| format!("Played {v} {unit}{} ago", if v == 1 { "" } else { "s" });
    match now.saturating_sub(then) {
        s if s < 3600 => "Played just now".into(),
        s if s < 86_400 => n(s / 3600, "hour"),
        s if s < 30 * 86_400 => n(s / 86_400, "day"),
        s if s < 365 * 86_400 => n(s / (30 * 86_400), "month"),
        s => n(s / (365 * 86_400), "year"),
    }
}

/// Search: every typed word starts a word of the name, or the letters are the name's initials ("cod" finds Call of Duty).
pub fn matches(name: &str, query: &str) -> bool {
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (n, q) = (words(name), words(query));
    if q.is_empty() { return true }
    let initials: String = n.iter().filter_map(|w| w.chars().next()).collect();
    q.iter().all(|q| n.iter().any(|w| w.starts_with(q.as_str()))) || (q.len() == 1 && q[0].len() > 1 && initials.starts_with(&q[0])) || name.to_lowercase().contains(&query.trim().to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_words_initials_and_parts() {
        assert!(matches("Call of Duty®", "duty call"));
        assert!(matches("Call of Duty®", "cod"));
        assert!(matches("Counter-Strike 2", "strike"));
        assert!(matches("Counter-Strike 2", "counter-s"));
        assert!(!matches("Counter-Strike 2", "duty"));
        assert!(matches("Anything", "  "));
    }

    #[test]
    fn sizes_and_ages_read_well() {
        assert_eq!(size_text(166_154_096_748), "155 GB");
        assert_eq!(size_text(500 * 1024 * 1024), "500 MB");
        assert_eq!(size_text(2 * 1024 * 1024 * 1024 * 1024), "2.00 TB");
        assert_eq!(ago_text(0, 100), "Not played yet");
        assert_eq!(ago_text(1_000_000, 1_000_000 + 7200), "Played 2 hours ago");
        assert_eq!(ago_text(1_000_000, 1_000_000 + 86_400), "Played 1 day ago");
        assert_eq!(ago_text(2_000_000, 1_000_000), "Played just now", "a clock set back must not underflow");
    }
}
