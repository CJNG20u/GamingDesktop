//! The part of Gaming Mode that needs no administrator: common background apps get Windows' efficiency mode and give up their
//! memory first, and Windows' transparency is off. Nothing is closed. What was changed is written down before it is changed, so
//! the next start puts it back when this one did not get to it.
use crate::settings;
use serde_json::{Value, json};
use std::{collections::HashSet, fs, path::PathBuf, sync::Mutex, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, UI::WindowsAndMessaging::*}, core::w};
use winrust_common::{audio, calm, reg};

/// Apps many people leave running behind a game. Left out on purpose: voice chat and recording, overlays (Steam, Xbox), anti-cheat,
/// tools for fans, lights and mice, VPNs, and every program that is not known here.
pub const APPS: [&str; 45] = [
    // browsers
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe",
    // cloud storage
    "onedrive.exe", "onedrive.sync.service.exe", "dropbox.exe", "googledrivefs.exe", "iclouddrive.exe", "icloudservices.exe", "megasync.exe", "box.exe",
    // work and messages
    "ms-teams.exe", "teams.exe", "slack.exe", "outlook.exe", "olk.exe", "telegram.exe", "signal.exe", "notion.exe", "evernote.exe",
    // music: only while nothing plays
    "spotify.exe", "itunes.exe", "ituneshelper.exe",
    // other shops
    "epicgameslauncher.exe", "epicwebhelper.exe", "eadesktop.exe", "upc.exe", "uplaywebcore.exe", "battle.net.exe", "galaxyclient.exe", "galaxyclient helper.exe",
    // helpers and updaters
    "widgets.exe", "widgetboard.exe", "crossdeviceresume.exe", "phoneexperiencehost.exe", "creative cloud.exe", "ccxprocess.exe", "adobecollabsync.exe", "googleupdate.exe", "microsoftedgeupdate.exe", "jusched.exe",
];
const LOOKS: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const EVERY: Duration = Duration::from_secs(5);

/// Whether it is on. Held during every change, so that nothing is slowed after `end`.
static ON: Mutex<bool> = Mutex::new(false);

fn note() -> PathBuf { settings::dir().join("gaming-mode.json") }

fn transparency(on: bool) {
    if !reg::set_dword(LOOKS, "EnableTransparency", on as u32) { return }
    // running programs look again
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 100, None); }
}

/// Windows shows transparency unless it is told not to.
fn was_clear(note: &str) -> bool { serde_json::from_str::<Value>(note).is_ok_and(|v| v["transparency"] == true) }

pub fn begin() {
    let clear = {
        let mut on = ON.lock().unwrap_or_else(|e| e.into_inner());
        let clear = reg::get_dword(LOOKS, "EnableTransparency") != Some(0);
        let _ = fs::create_dir_all(settings::dir());
        if fs::write(note(), json!({"transparency": clear}).to_string()).is_err() { return }
        *on = true;
        clear
    };
    if clear { transparency(false) }
}

/// Everything as it was. Also for what a start that was cut off left behind; otherwise it does nothing.
pub fn end() {
    let clear = {
        let mut on = ON.lock().unwrap_or_else(|e| e.into_inner());
        *on = false;
        let Ok(text) = fs::read_to_string(note()) else { return };
        calm::wake_listed(&APPS);
        was_clear(&text)
    };
    if clear { transparency(true) }
    let _ = fs::remove_file(note());
}

/// Called twice a second: looks at everything now and then, and at once when another program came to the front.
pub struct Watch { front: u32, looked: Option<Instant>, slowed: usize }

impl Watch {
    pub fn new() -> Watch { Watch { front: 0, looked: None, slowed: 0 } }

    /// How many apps are slowed now.
    pub fn look(&mut self) -> usize {
        let mut front = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut front)); }
        if front == self.front && self.looked.is_some_and(|t| t.elapsed() < EVERY) { return self.slowed }
        (self.front, self.looked) = (front, Some(Instant::now()));
        let sound: Option<HashSet<u32>> = audio::playing();
        let on = ON.lock().unwrap_or_else(|e| e.into_inner());
        self.slowed = if *on { calm::hold(&APPS, front, sound.as_ref()) } else { 0 };
        self.slowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_lower_case_and_leaves_out_what_a_game_needs() {
        for a in APPS { assert_eq!(a, a.to_lowercase()); assert!(a.ends_with(".exe")) }
        for n in ["discord.exe", "obs64.exe", "steam.exe", "steamwebhelper.exe", "gamebar.exe", "dwm.exe", "explorer.exe", "svchost.exe", "gaming-desktop.exe"] { assert!(!APPS.contains(&n), "{n}") }
    }

    #[test]
    fn transparency_comes_back_only_for_who_had_it() {
        assert!(was_clear(r#"{"transparency":true}"#));
        assert!(!was_clear(r#"{"transparency":false}"#) && !was_clear("{ cut o"));
    }

    /// By hand: slows the apps that run now for a moment. `cargo test -p gaming-desktop -- --ignored --nocapture --test-threads=1 slows_the_real`
    #[test]
    #[ignore = "changes running programs for a moment"]
    fn slows_the_real_apps_and_puts_everything_back() {
        assert!(!note().exists(), "Gaming Mode is on");
        let before = reg::get_dword(LOOKS, "EnableTransparency");
        begin();
        assert_eq!(reg::get_dword(LOOKS, "EnableTransparency"), Some(0));
        let mut w = Watch::new();
        let t = Instant::now();
        let n = w.look();
        let first = t.elapsed();
        let t = Instant::now();
        assert_eq!(w.look(), n);
        println!("{n} slowed; a full look {first:?}, a short one {:?}", t.elapsed());
        std::thread::sleep(Duration::from_secs(4)); // to be looked at from outside
        end();
        assert_eq!(reg::get_dword(LOOKS, "EnableTransparency").unwrap_or(1), before.unwrap_or(1));
        assert!(!note().exists());
        w.looked = None;
        assert_eq!(w.look(), 0, "nothing is slowed after the end");
    }
}
