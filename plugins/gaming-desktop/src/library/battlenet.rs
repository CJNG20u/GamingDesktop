//! Battle.net: its games register an uninstaller that names the product (`--uid=`). The client starts them by a short code.
use crate::model::*;
use std::path::PathBuf;
use winrust_common::reg;

/// Product -> the code the client's `launch` command takes. Editions add a suffix to the product (`fenris_beta`).
const CODES: [(&str, &str); 26] = [
    ("wow_classic_era", "WoWC"), ("wow_classic", "WoWC"), ("wow", "WoW"), ("s1", "S1"), ("s2", "S2"), ("hs_beta", "WTCG"), ("hero", "Hero"), ("heroes", "Hero"), ("prometheus", "Pro"), ("pro", "Pro"),
    ("diablo3", "D3"), ("d3", "D3"), ("fenris", "Fen"), ("osi", "OSI"), ("anbs", "ANBS"), ("w3", "W3"), ("viper", "VIPR"), ("odin", "ODIN"), ("lazarus", "LAZR"), ("zeus", "ZEUS"),
    ("rtro", "RTRO"), ("wlby", "WLBY"), ("fore", "FORE"), ("auks", "AUKS"), ("gryphon", "GRY"), ("aqua", "AQUA"),
];

pub fn games() -> Vec<Game> {
    let mut client = None;
    let mut found = vec![];
    for key in super::uninstall_entries() {
        let t = |n: &str| reg::get_text(&key, n).filter(|v| !v.is_empty());
        let Some(uninstall) = t("UninstallString") else { continue };
        if !uninstall.to_lowercase().contains("battle.net") { continue }
        let (Some(name), Some(dir)) = (t("DisplayName"), t("InstallLocation")) else { continue };
        let Some(uid) = product(&uninstall) else { continue };
        if uid == "battle.net" { client = Some(PathBuf::from(dir)) } else { found.push((uid, name, PathBuf::from(dir), t("DisplayIcon"))) }
    }
    let exe = client.map(|c| c.join("Battle.net.exe")).filter(|e| e.is_file())
        .or_else(|| Some(PathBuf::from(winrust_common::launch::program_files_x86_dir()?).join(r"Battle.net\Battle.net.exe")).filter(|e| e.is_file()));
    let Some(exe) = exe else { return vec![] };
    found.into_iter().map(|(uid, name, dir, ico)| {
        let ico = ico.map(|i| i.split(',').next().unwrap_or_default().trim_matches('"').to_string());
        let art = Art { icon: ico, ..Default::default() };
        Game {
            id: format!("battlenet:{uid}"), name, platform: Platform::BattleNet, installed: dir.is_dir(), size: super::folder_size(&dir), dir: Some(dir), last_played: 0, minutes: 0,
            cover: art.clone(), wide: art.clone(), hero: art, launch: Launch::Exe { path: exe.clone(), args: command(&uid) }, manage: Some(Launch::Exe { path: exe.clone(), args: vec![] }),
        }
    }).collect()
}

/// `"...\Blizzard Uninstaller.exe" --lang=enUS --uid=s2 --displayname="StarCraft II"` -> `s2`.
fn product(uninstall: &str) -> Option<String> {
    let at = uninstall.find("--uid=")? + 6;
    let id: String = uninstall[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.')).collect();
    (!id.is_empty()).then(|| id.to_lowercase())
}

/// An unknown (newer) product still opens the client, where the game is one click away.
fn command(uid: &str) -> Vec<String> {
    CODES.iter().find(|(p, _)| uid == *p || uid.strip_prefix(p).is_some_and(|r| r.starts_with('_'))).map(|(_, c)| format!("--exec=launch {c}")).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn products_are_read_and_started_by_their_code() {
        let u = r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=fenris --displayname="Diablo IV""#;
        assert_eq!(product(u).as_deref(), Some("fenris"));
        assert_eq!(product(r#""x.exe" --uid="#), None);
        assert_eq!(command("fenris"), ["--exec=launch Fen"]);
        assert_eq!(command("s2_enus"), ["--exec=launch S2"]);
        assert_eq!(command("wow_classic_era"), ["--exec=launch WoWC"]);
        assert!(command("brand_new_game").is_empty());
    }
}
