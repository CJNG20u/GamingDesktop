//! Gaming Desktop instead of the Windows desktop: Windows starts `gaming-desktop.exe --shell` at sign-in where it would start
//! Explorer (HKCU Winlogon\Shell: this user only). That copy has no window. It keeps the real one running, and when that keeps
//! failing it takes itself out of the sign-in and gives the Windows desktop back: nobody is left with an empty screen.
//!
//! An installed WinRust is not changed. Its sign-in tasks bring its desktop up below ours, which is what "Switch to desktop" shows.
//! Without WinRust, Explorer comes up below ours: it starts the user's startup programs, and what sits on its desktop needs it.
use std::{path::Path, process::Command, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*}, core::{PCWSTR, w}};
use winrust_common::{launch, proc, reg, settings};

pub const WATCH: &str = "--shell";
/// The window, started by `--shell`: comes up over whatever else is starting, and reports a failure instead of showing it.
pub const SESSION: &str = "--session";
pub const SWITCH: &str = "--replace-desktop";

const WINLOGON: &str = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const TRIES: usize = 3;
const SPELL: Duration = Duration::from_secs(60);
/// Held by `--shell` as long as it runs.
const WATCHED: PCWSTR = w!("Local\\GamingDesktop-Shell");
/// An Explorer that has lived so long has started the startup programs.
const SETTLED: Duration = Duration::from_secs(60);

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
    let _one = unsafe { CreateMutexW(None, false, WATCHED) };
    // Explorer crashed, and Windows starts its shell again: us. The window is still there, only the desktop below it is not.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { explorer_below(); return 0 }
    if !winrust() {
        std::thread::spawn(|| {
            let t = Instant::now(); // our window first
            while !on_screen() && t.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(100)) }
            explorer_below();
        });
    }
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

/// WinRust's own desktop is installed. At sign-in it can take a while to come up, and an Explorer must not take its place.
fn winrust() -> bool { Path::new(&launch::program_files_dir()).join(r"rust-explorer\rs-shell.exe").is_file() }

fn on_screen() -> bool { unsafe { FindWindowW(w!("GamingDesktopMain"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) } }

/// A desktop below our window. While the window is on the screen it keeps the front: Explorer takes that as it comes up.
fn explorer_below() {
    let giving = std::thread::spawn(give_desktop);
    let mut up: Option<Instant> = None;
    while !giving.is_finished() && up.is_none_or(|t| t.elapsed() < Duration::from_secs(10)) {
        if up.is_none() && settings::explorer_ready() { up = Some(Instant::now()) }
        if desktop_in_front() && on_screen() { crate::win::run(0, false); }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = giving.join();
}

/// Nothing the user opened: the desktop or its taskbar has the focus.
fn desktop_in_front() -> bool {
    let mut class = [0u16; 32];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) }.max(0) as usize;
    matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
}

/// Leaves the user with a desktop: WinRust's, which may still be starting, else Explorer's.
pub fn give_desktop() {
    if !start_explorer() { return }
    // once is enough: an Explorer started later in this session leaves the startup programs alone. One that crashed at its
    // start has not got to them, and the next one does it
    let t = Instant::now();
    while t.elapsed() < SETTLED { if !settings::explorer_shell() { return } std::thread::sleep(Duration::from_secs(1)) }
    settings::mark_autostart_done();
}

/// One at a time, from whichever of our processes. True when Explorer was started and may start the startup programs.
fn start_explorer() -> bool {
    let turn = unsafe { CreateMutexW(None, false, w!("Local\\GamingDesktop-Desktop")) };
    if let Ok(h) = turn { unsafe { WaitForSingleObject(h, 60_000); } }
    let started = explorer_if_missing();
    if let Ok(h) = turn { unsafe { let _ = ReleaseMutex(h); let _ = CloseHandle(h); } }
    started
}

fn explorer_if_missing() -> bool {
    // the helper that rested the desktop is bringing it back
    let helped = std::env::args().nth(1).as_deref() != Some(crate::rest::HELPER) && crate::rest::resting();
    let t = Instant::now();
    // WinRust's overlay looks after its own desktop and ends an Explorer beside it
    while !desktop_up() && t.elapsed() < Duration::from_secs(if proc::pids("rs-shell.exe").is_empty() && !helped { 5 } else { 30 }) { std::thread::sleep(Duration::from_millis(250)) }
    if desktop_up() { return false }
    // Explorer shows only a folder window while another program is registered as the shell
    let was = replaces();
    if was { replace(false); }
    // WinRust starts them itself, and a session that began with Explorer has them already
    let first = !winrust() && unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, WATCHED).map(|h| { let _ = CloseHandle(h); }).is_ok() };
    if !first { settings::mark_autostart_done(); }
    let _ = proc::start_shell_explorer();
    let t = Instant::now();
    while !settings::explorer_ready() && t.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(250)) }
    if was { replace(true); }
    first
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
