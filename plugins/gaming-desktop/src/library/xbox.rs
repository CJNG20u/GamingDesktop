//! Xbox and Microsoft Store games: packages of this user that carry a `MicrosoftGame.config`, or that sign in to Xbox Live
//! (older Store games). The manifest gives the app id that Windows itself starts them by.
use crate::model::*;
use std::{fs, path::{Path, PathBuf}};
use windows::{Management::Deployment::PackageManager, core::HSTRING};

pub fn games() -> Vec<Game> {
    let read = || -> windows::core::Result<Vec<Game>> {
        let mut found = vec![];
        for p in PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())? {
            if p.IsFramework().unwrap_or(true) || p.IsResourcePackage().unwrap_or(false) { continue }
            let (Ok(id), Ok(dir)) = (p.Id(), p.InstalledLocation().and_then(|l| l.Path())) else { continue };
            let (Ok(name), Ok(family)) = (id.Name(), id.FamilyName()) else { continue };
            // no DisplayName call here: it loads resources for each of some two hundred packages
            if let Some(g) = game(Path::new(&dir.to_string()), &name.to_string(), &family.to_string(), || p.DisplayName().map(|n| n.to_string()).unwrap_or_default()) { found.push(g) }
        }
        Ok(found)
    };
    read().unwrap_or_default()
}

/// Xbox programs that are not games but sign in to Xbox Live as well.
fn system(package: &str) -> bool {
    let p = package.to_lowercase();
    ["microsoft.gamingapp", "microsoft.xbox", "microsoft.gamingservices", "microsoft.windowsstore", "microsoft.storepurchaseapp"].iter().any(|s| p.starts_with(s))
}

fn game(dir: &Path, package: &str, family: &str, display: impl Fn() -> String) -> Option<Game> {
    if system(package) { return None }
    let config = fs::read_to_string(dir.join("MicrosoftGame.config")).ok();
    let manifest = fs::read_to_string(dir.join("AppxManifest.xml")).ok()?;
    if config.is_none() && !manifest.contains("ms-xbl-") { return None }
    let app = manifest.split("<Application ").nth(1).and_then(|a| attribute(a, "Id"))?;
    let shell = config.as_deref().and_then(|c| c.split("<ShellVisuals").nth(1)).and_then(|s| s.split("/>").next());
    let file = |n: &str| shell.and_then(|s| attribute(s, n)).map(|f| dir.join(f)).filter(|f| f.is_file());
    let aumid = format!("{family}!{app}");
    let name = Some(display()).filter(|n| !n.is_empty() && !n.starts_with("ms-resource:"))
        .or_else(|| shell.and_then(|s| attribute(s, "DefaultDisplayName")))?;
    let art = |names: &[&str]| Art { files: names.iter().filter_map(|n| file(n)).collect(), url: None, icon: Some(format!(r"shell:AppsFolder\{aumid}")) };
    let folder = content(dir);
    Some(Game {
        id: format!("xbox:{family}"), name, platform: Platform::Xbox, installed: true, size: super::folder_size(&folder), dir: Some(folder), last_played: 0, minutes: 0,
        cover: art(&["Square480x480Logo", "StoreLogo", "Square150x150Logo"]), hero: art(&["SplashScreenImage"]), wide: art(&["Wide310x150Logo", "SplashScreenImage"]), launch: Launch::App(aumid), manage: None,
    })
}

/// WindowsApps holds only a link for games installed to `XboxGames`; the folder people can open is behind it.
fn content(dir: &Path) -> PathBuf {
    fs::canonicalize(dir).ok().map(|p| PathBuf::from(p.display().to_string().trim_start_matches(r"\\?\"))).unwrap_or_else(|| dir.into())
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let head = tag.split('>').next()?;
    let at = head.match_indices(name).find(|(i, _)| head[..*i].chars().last().is_none_or(char::is_whitespace) && head[i + name.len()..].trim_start().starts_with('='))?.0;
    let rest = head[at + name.len()..].trim_start().strip_prefix('=')?.trim_start();
    let q = rest.chars().next().filter(|q| matches!(q, '"' | '\''))?;
    rest[1..].split(q).next().map(|v| v.replace("&amp;", "&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_with_a_game_config_is_a_game() {
        let d = std::env::temp_dir().join(format!("gaming-desktop-xbox-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("AppxManifest.xml"), r#"<Package><Applications><Application Executable="GameLaunchHelper.exe" Id="Game"><x/></Application></Applications></Package>"#).unwrap();
        let get = |pkg: &str| game(&d, pkg, "Studio.Halo_8we", || "ms-resource:Title".into());
        assert!(get("Studio.Halo").is_none(), "an ordinary app");
        fs::write(d.join("logo.png"), "x").unwrap();
        fs::write(d.join("MicrosoftGame.config"), r#"<Game><ShellVisuals DefaultDisplayName="Halo &amp; Co" StoreLogo="logo.png" Square480x480Logo="missing.png" /></Game>"#).unwrap();
        let g = get("Studio.Halo").unwrap();
        assert_eq!((g.name.as_str(), &g.launch), ("Halo & Co", &Launch::App("Studio.Halo_8we!Game".into())));
        assert_eq!(g.cover.files, [d.join("logo.png")]);
        assert!(get("Microsoft.XboxGamingOverlay").is_none());
        fs::remove_dir_all(&d).unwrap();
    }
}
