//! GOG: the installers write every game to the registry. With Galaxy installed it starts the game (cloud saves, time
//! played); without it the game's own program does, which is how GOG's own shortcuts work.
use crate::model::*;
use std::path::{Path, PathBuf};
use winrust_common::reg;

const GAMES: &str = r"HKLM\SOFTWARE\WOW6432Node\GOG.com\Games";
const CLIENT: &str = r"HKLM\SOFTWARE\WOW6432Node\GOG.com\GalaxyClient";

pub fn games() -> Vec<Game> {
    let galaxy = reg::get_text(&format!(r"{CLIENT}\paths"), "client").zip(reg::get_text(CLIENT, "clientExecutable")).map(|(d, e)| PathBuf::from(d).join(e)).filter(|p| p.is_file());
    reg::subkeys(GAMES).iter().filter_map(|k| {
        let t = |n: &str| reg::get_text(&format!(r"{GAMES}\{k}"), n).filter(|v| !v.is_empty());
        if t("dependsOn").is_some() { return None } // an add-on
        game(&t("gameID").unwrap_or_else(|| k.clone()), t("gameName")?, PathBuf::from(t("path")?), PathBuf::from(t("exe")?), t("launchParam"), galaxy.as_deref())
    }).collect()
}

fn game(id: &str, name: String, dir: PathBuf, exe: PathBuf, args: Option<String>, galaxy: Option<&Path>) -> Option<Game> {
    if !id.bytes().all(|b| b.is_ascii_digit()) { return None } // it goes into a command line and an address
    let launch = match galaxy {
        Some(g) => Launch::Exe { path: g.into(), args: vec!["/command=runGame".into(), format!("/gameId={id}"), format!("/path={}", dir.display())] },
        None => Launch::Exe { path: exe.clone(), args: args.iter().flat_map(|a| a.split_whitespace()).map(str::to_string).collect() },
    };
    let installed = exe.is_file();
    let art = |kind: &str| Art { files: vec![], url: Some(format!("gog:{id}:{kind}")), icon: icon(&exe).icon };
    Some(Game {
        id: format!("gog:{id}"), name, platform: Platform::Gog, installed, size: if installed { super::folder_size(&dir) } else { 0 }, last_played: 0, minutes: 0,
        cover: art("boxArtImage"), hero: art("galaxyBackgroundImage"), wide: art("galaxyBackgroundImage"), launch,
        manage: galaxy.map(|_| Launch::Open(format!("goggalaxy://openGameView/{id}"))), dir: Some(dir),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn galaxy_starts_the_game_when_it_is_there() {
        let make = |id: &str, g: Option<&Path>| game(id, "Witcher".into(), r"C:\GOG Games\W".into(), r"C:\GOG Games\W\w.exe".into(), Some("-a -b".into()), g);
        assert_eq!(make("12", Some(Path::new(r"C:\G\GalaxyClient.exe"))).unwrap().launch,
            Launch::Exe { path: r"C:\G\GalaxyClient.exe".into(), args: vec!["/command=runGame".into(), "/gameId=12".into(), r"/path=C:\GOG Games\W".into()] });
        assert_eq!(make("12", None).unwrap().launch, Launch::Exe { path: r"C:\GOG Games\W\w.exe".into(), args: vec!["-a".into(), "-b".into()] });
        assert!(make("12&x=1", None).is_none());
    }
}
