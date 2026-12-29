//! Closing the apps a person picked, once, when Gaming Mode goes on. An app is asked first, as its own X would. One that keeps its
//! window (it asks about unsaved work) or has sound (a call) stays open; only what lives on without a window is ended.
use crate::system;
use std::{collections::HashSet, path::Path, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, System::{ProcessStatus::*, Threading::*}, UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE}};
use winrust_common::{audio, proc};

/// A name and its programs, in lower case.
pub type App = (&'static str, &'static [&'static str]);

/// What can be picked.
pub const APPS: [App; 31] = [
    ("Adobe Creative Cloud", &["creative cloud.exe", "ccxprocess.exe", "adobecollabsync.exe"]),
    ("Arc", &["arc.exe"]),
    ("Battle.net", &["battle.net.exe"]),
    ("Box", &["box.exe"]),
    ("Brave", &["brave.exe"]),
    ("Discord", &["discord.exe"]),
    ("Dropbox", &["dropbox.exe"]),
    ("EA app", &["eadesktop.exe"]),
    ("Epic Games Launcher", &["epicgameslauncher.exe", "epicwebhelper.exe"]),
    ("Evernote", &["evernote.exe"]),
    ("Firefox", &["firefox.exe"]),
    ("GOG Galaxy", &["galaxyclient.exe", "galaxyclient helper.exe"]),
    ("Google Chrome", &["chrome.exe"]),
    ("Google Drive", &["googledrivefs.exe"]),
    ("iCloud", &["iclouddrive.exe", "icloudservices.exe"]),
    ("iTunes", &["itunes.exe", "ituneshelper.exe"]),
    ("MEGA", &["megasync.exe"]),
    ("Microsoft Edge", &["msedge.exe"]),
    ("Microsoft Teams", &["ms-teams.exe", "teams.exe"]),
    ("Notion", &["notion.exe"]),
    ("OneDrive", &["onedrive.exe", "onedrive.sync.service.exe"]),
    ("Opera", &["opera.exe"]),
    ("Outlook", &["outlook.exe", "olk.exe"]),
    ("Phone Link", &["phoneexperiencehost.exe", "crossdeviceresume.exe"]),
    ("Signal", &["signal.exe"]),
    ("Slack", &["slack.exe"]),
    ("Spotify", &["spotify.exe"]),
    ("Telegram", &["telegram.exe"]),
    ("Ubisoft Connect", &["upc.exe", "uplaywebcore.exe"]),
    ("Vivaldi", &["vivaldi.exe"]),
    ("Windows Widgets", &["widgets.exe", "widgetboard.exe"]),
];

/// An app that runs now, and the memory it holds in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Running { pub name: &'static str, pub memory: u64 }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report { pub closed: usize, pub kept: Vec<&'static str> }

impl Report {
    pub fn text(&self) -> Option<String> {
        let closed = match self.closed { 0 => None, 1 => Some("1 app closed".to_string()), n => Some(format!("{n} apps closed")) };
        let kept = (!self.kept.is_empty()).then(|| format!("Still open: {}", self.kept.join(", ")));
        match (closed, kept) { (Some(a), Some(b)) => Some(format!("{a}. {b}")), (a, b) => a.or(b) }
    }
}

/// None for a program of another user, which is not ours to close.
fn memory(pid: u32) -> Option<u64> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of_val(&m) as u32;
        let ok = K32GetProcessMemoryInfo(h, (&raw mut m).cast(), size).as_bool();
        let _ = CloseHandle(h);
        ok.then_some(m.PrivateUsage as u64)
    }
}

fn of(app: &App, all: &[(u32, String)]) -> Vec<u32> { all.iter().filter(|(_, n)| app.1.contains(&n.to_lowercase().as_str())).map(|p| p.0).collect() }

pub fn running() -> Vec<Running> {
    let all = proc::list();
    APPS.iter().filter_map(|a| {
        let each: Vec<u64> = of(a, &all).into_iter().filter_map(memory).collect();
        (!each.is_empty()).then(|| Running { name: a.0, memory: each.iter().sum() })
    }).collect()
}

/// Takes some seconds: for a thread.
pub fn close(picked: &[String]) -> Report {
    let apps: Vec<App> = APPS.into_iter().filter(|a| picked.iter().any(|p| p == a.0)).collect();
    if apps.is_empty() { return Report::default() }
    // unknown sounds could be a call: then nothing is closed
    close_these(&apps, audio::playing().as_ref(), Duration::from_secs(10), Duration::from_secs(3))
}

/// `patience`: how long a window may take to go. `grace`: how long a program without one may take to end by itself.
fn close_these(apps: &[App], sound: Option<&HashSet<u32>>, patience: Duration, grace: Duration) -> Report {
    let mut report = Report::default();
    let windows_of = |a: &App| -> Vec<system::Win> { system::windows().into_iter().filter(|w| Path::new(&w.exe).file_name().is_some_and(|n| a.1.contains(&n.to_string_lossy().to_lowercase().as_str()))).collect() };
    let alive = |a: &App| -> Vec<u32> { of(a, &proc::list()).into_iter().filter(|p| memory(*p).is_some()).collect() };
    let mut open: Vec<(App, Option<Instant>)> = vec![];
    for a in apps {
        let pids = alive(a);
        if pids.is_empty() { continue }
        if sound.is_none_or(|s| pids.iter().any(|p| s.contains(p))) { report.kept.push(a.0); continue }
        for w in windows_of(a) { let _ = unsafe { PostMessageW(Some(HWND(w.hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }; }
        open.push((*a, None));
    }
    let start = Instant::now();
    while !open.is_empty() {
        std::thread::sleep(Duration::from_millis(200));
        open.retain_mut(|(a, hidden)| {
            let pids = alive(a);
            if pids.is_empty() { report.closed += 1; return false }
            if !windows_of(a).is_empty() {
                *hidden = None;
                if start.elapsed() < patience { return true }
                report.kept.push(a.0);
                return false;
            }
            let since = hidden.get_or_insert_with(Instant::now).elapsed();
            if since >= grace { pids.into_iter().for_each(proc::kill) }
            if since < grace + Duration::from_secs(2) { return true }
            report.kept.push(a.0); // it cannot be ended, or something starts it again
            false
        });
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::{Command, Stdio}, os::windows::process::CommandExt};

    #[test]
    fn the_list_can_be_matched_and_holds_nothing_a_game_needs() {
        let mut names = HashSet::new();
        for (name, exes) in APPS {
            assert!(names.insert(name) && !exes.is_empty());
            for e in exes { assert_eq!(*e, e.to_lowercase()); assert!(e.ends_with(".exe") && !["steam.exe", "steamwebhelper.exe", "gamebar.exe", "explorer.exe", "msedgewebview2.exe"].contains(e), "{e}") }
        }
    }

    #[test]
    fn the_report_names_what_stayed_open() {
        assert_eq!(Report::default().text(), None);
        assert_eq!(Report { closed: 1, kept: vec![] }.text().unwrap(), "1 app closed");
        assert_eq!(Report { closed: 2, kept: vec!["Slack", "Outlook"] }.text().unwrap(), "2 apps closed. Still open: Slack, Outlook");
    }

    #[test]
    fn a_program_without_a_window_is_ended_unless_it_has_sound() {
        let dir = std::env::temp_dir().join(format!("gaming-desktop-close-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("gd-close-test.exe");
        fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
        let mut child = Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap();
        let apps: [App; 1] = [("Test", &["gd-close-test.exe"])];
        let go = |sound: Option<&HashSet<u32>>| close_these(&apps, sound, Duration::from_secs(2), Duration::from_millis(300));
        let kept = Report { closed: 0, kept: vec!["Test"] };
        assert_eq!(go(Some(&HashSet::from([child.id()]))), kept);
        assert_eq!(go(None), kept);
        assert!(child.try_wait().unwrap().is_none(), "still running");
        assert_eq!(go(Some(&HashSet::new())), Report { closed: 1, kept: vec![] });
        child.wait().unwrap();
        assert_eq!(go(Some(&HashSet::new())), Report::default(), "nothing runs any more");
        let _ = fs::remove_dir_all(&dir);
    }

    /// By hand: two small windows appear for some seconds.
    #[test]
    #[ignore = "opens windows"]
    fn a_window_that_asks_stays_and_one_that_hides_is_ended() {
        let dir = std::env::temp_dir().join(format!("gaming-desktop-ask-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let start = |exe: &str, on_close: &str| {
            let to = dir.join(exe);
            fs::copy(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", &to).unwrap();
            let script = format!("Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = 'Close test'; $f.Add_FormClosing({{ $_.Cancel = $true; {on_close} }}); $f.Show(); [Windows.Forms.Application]::Run()");
            Command::new(to).args(["-NoProfile", "-Command", &script]).creation_flags(0x0800_0000).spawn().unwrap()
        };
        let mut asks = start("gd-asks.exe", "");
        let mut hides = start("gd-hides.exe", "$f.Hide()");
        let end = Instant::now() + Duration::from_secs(20);
        while system::windows().iter().filter(|w| w.title == "Close test").count() < 2 && Instant::now() < end { std::thread::sleep(Duration::from_millis(200)) }
        let r = close_these(&[("Asks", &["gd-asks.exe"]), ("Hides", &["gd-hides.exe"])], Some(&HashSet::new()), Duration::from_secs(4), Duration::from_secs(1));
        let running = asks.try_wait().unwrap().is_none();
        let _ = (asks.kill(), hides.kill(), asks.wait(), hides.wait());
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(r, Report { closed: 1, kept: vec!["Asks"] });
        assert!(running);
    }
}
