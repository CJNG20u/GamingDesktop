//! Gaming Desktop instead of the Windows desktop: Windows starts `gaming-desktop.exe --shell` at sign-in where it would start
//! Explorer (HKCU Winlogon\Shell: this user only). That copy has no window. It keeps the real one running, and when that keeps
//! failing it takes itself out of the sign-in and gives the Windows desktop back: nobody is left with an empty screen.
//!
//! An installed WinRust is not changed. Its sign-in tasks bring its desktop up below ours, which is what "Switch to desktop" shows.
use std::{path::Path, process::Command, time::{Duration, Instant}};
use windows::{Win32::UI::WindowsAndMessaging::*, core::w};
use winrust_common::{proc, reg, settings};

pub const WATCH: &str = "--shell";
/// The window, started by `--shell`: comes up over whatever else is starting, and reports a failure instead of showing it.
pub const SESSION: &str = "--session";
pub const SWITCH: &str = "--replace-desktop";

const WINLOGON: &str = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const TRIES: usize = 3;
const SPELL: Duration = Duration::from_secs(60);

/// What Windows is told to start. It splits an unquoted line at the first space.
fn line(exe: &Path) -> String {
    let exe = exe.display().to_string();
    if exe.contains(' ') { format!("\"{exe}\" {WATCH}") } else { format!("{exe} {WATCH}") }
}

fn ours(shell: &str) -> bool { let s = shell.to_lowercase(); s.contains("gaming-desktop") && s.trim_end().ends_with(WATCH) }

/// Whether the next sign-in starts Gaming Desktop instead of the Windows desktop.
pub fn replaces() -> bool { reg::get_text(WINLOGON, "Shell").is_some_and(|s| ours(&s)) }

pub fn replace(on: bool) -> bool {
    if on { return std::env::current_exe().is_ok_and(|e| reg::set_text(WINLOGON, "Shell", &line(&e))) && replaces() }
    // someone else's shell is not ours to remove
    !replaces() || reg::delete_value(WINLOGON, "Shell")
}

/// `--replace-desktop on|off`, for a console or a rescue.
pub fn switch(to: Option<&str>) -> i32 {
    match to { Some("on") => !replace(true) as i32, Some("off") => !replace(false) as i32, _ => 2 }
}

/// Runs the window until it ends by itself. False = it failed `TRIES` times within `SPELL`.
fn keep(mut run: impl FnMut() -> i32) -> bool {
    let mut failed: Vec<Instant> = vec![];
    loop {
        if run() == 0 { return true }
        failed.retain(|t| t.elapsed() < SPELL);
        failed.push(Instant::now());
        if failed.len() >= TRIES { return false }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn watch() -> i32 {
    let Ok(exe) = std::env::current_exe() else { return 1 };
    let fine = keep(|| Command::new(&exe).arg(SESSION).status().ok().and_then(|s| s.code()).unwrap_or(1));
    if unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 { return 0 } // signing out ends the window as well
    if !fine { replace(false); }
    give_desktop();
    if !fine {
        unsafe { MessageBoxW(None, w!("Gaming Desktop stopped working several times, so you have your normal desktop back.\n\nIt will not replace the desktop at the next sign-in. You can turn that on again in its Settings."), w!("Gaming Desktop"), MB_ICONWARNING | MB_SETFOREGROUND); }
    }
    !fine as i32
}

/// WinRust's desktop or Explorer's. Not any "Progman": ShellAppRuntime, which only serves Store apps, has an empty one.
fn desktop_up() -> bool { unsafe { FindWindowW(w!("Progman"), w!("rs-desktop")).is_ok() || settings::explorer_shell() } }

/// Leaves the user with a desktop: WinRust's, which may still be starting, else Explorer's.
pub fn give_desktop() {
    // the helper that rested the desktop is bringing it back
    let helped = std::env::args().nth(1).as_deref() != Some(crate::rest::HELPER) && crate::rest::resting();
    let t = Instant::now();
    // WinRust's overlay looks after its own desktop and ends an Explorer beside it
    while !desktop_up() && t.elapsed() < Duration::from_secs(if proc::pids("rs-shell.exe").is_empty() && !helped { 5 } else { 30 }) { std::thread::sleep(Duration::from_millis(250)) }
    if desktop_up() { return }
    // Explorer shows only a folder window while another program is registered as the shell
    let was = replaces();
    if was { replace(false); }
    settings::mark_autostart_done();
    let _ = proc::start_shell_explorer();
    let t = Instant::now();
    while !settings::explorer_ready() && t.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(250)) }
    if was { replace(true); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_gets_a_line_it_can_start_and_we_know_it_again() {
        assert_eq!(line(Path::new(r"C:\GamingDesktop\dist\gaming-desktop.exe")), r"C:\GamingDesktop\dist\gaming-desktop.exe --shell");
        assert_eq!(line(Path::new(r"C:\My Games\gaming-desktop.exe")), "\"C:\\My Games\\gaming-desktop.exe\" --shell");
        assert!(ours(&line(Path::new(r"C:\My Games\Gaming-Desktop.exe"))));
        for other in ["explorer.exe", "", r"C:\Program Files\rust-explorer\rs-shell.exe", r"C:\x\gaming-desktop.exe"] { assert!(!ours(other), "{other}") }
    }

    #[test]
    fn a_window_that_fails_is_started_again_and_one_that_keeps_failing_is_given_up() {
        let run = |codes: &[i32]| {
            let mut n = 0;
            let ok = keep(|| { n += 1; Command::new("cmd.exe").args(["/c", "exit", &codes[n - 1].to_string()]).status().unwrap().code().unwrap() });
            (ok, n)
        };
        assert_eq!(run(&[0]), (true, 1)); // Alt+F4
        assert_eq!(run(&[1, -1073740791, 0]), (true, 3)); // two crashes, then fine
        assert_eq!(run(&[1, 1, 1]), (false, 3));
    }
}
