//! The gaming launchers on this PC, found by the protocol each one registers.
use super::steam_root;
use crate::model::{Launch, Platform};
use std::path::PathBuf;
use winrust_common::reg;

/// `platform`: the one whose games the library knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Launcher { pub name: &'static str, pub platform: Option<Platform>, pub icon: Option<String>, pub open: Launch }

const PROTOCOLS: [(&str, Option<Platform>, &str, &str); 6] = [
    ("Battle.net", Some(Platform::BattleNet), "battlenet", "battlenet://"),
    ("Epic Games", Some(Platform::Epic), "com.epicgames.launcher", "com.epicgames.launcher://apps"),
    ("GOG Galaxy", Some(Platform::Gog), "goggalaxy", "goggalaxy://"),
    ("EA app", None, "origin2", "origin2://"),
    ("Ubisoft Connect", None, "uplay", "uplay://"),
    ("Riot Client", None, "riotclient", "riotclient://"),
];

/// The program in a registered command line: `"C:\\a b\\x.exe" "%1"`.
fn program(command: &str) -> Option<PathBuf> {
    let c = command.trim();
    let path = match c.strip_prefix('"') { Some(rest) => rest.split('"').next()?, None => &c[..c.to_lowercase().find(".exe")? + 4] };
    Some(PathBuf::from(path)).filter(|p| p.is_file())
}

pub fn launchers() -> Vec<Launcher> {
    let mut v = vec![];
    if let Some(r) = steam_root() { let exe = r.join("steam.exe"); v.push(Launcher { name: "Steam", platform: Some(Platform::Steam), icon: Some(exe.display().to_string()), open: Launch::Exe { path: exe, args: vec!["steam://open/games".into()] } }) }
    if reg::exists(r"HKCU\Software\Classes\msxbox", None) { v.push(Launcher { name: "Xbox", platform: Some(Platform::Xbox), icon: None, open: Launch::Open("msxbox://".into()) }) }
    for (name, platform, class, open) in PROTOCOLS {
        let command = [r"HKCU\Software\Classes", r"HKLM\SOFTWARE\Classes"].iter().find_map(|root| reg::get_text(&format!(r"{root}\{class}\shell\open\command"), ""));
        // a launcher that was removed can leave its protocol behind
        let Some(exe) = command.as_deref().and_then(program) else { continue };
        v.push(Launcher { name, platform, icon: Some(exe.display().to_string()), open: Launch::Open(open.into()) });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_read_from_its_command() {
        let ping = PathBuf::from(r"C:\Windows\System32\ping.exe");
        assert_eq!(program(r#""C:\Windows\System32\ping.exe" "%1""#), Some(ping.clone()));
        assert_eq!(program(r"C:\Windows\System32\ping.exe %1"), Some(ping));
        assert_eq!(program(r#""C:\gone\x.exe" "%1""#), None);
        assert_eq!(program(""), None);
        for l in launchers() { eprintln!("{l:?}") }
    }
}
