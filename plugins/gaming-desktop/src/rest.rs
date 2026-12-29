//! WinRust's desktop rests while Gaming Desktop covers it. Only when Gaming Desktop is the registered shell: otherwise an
//! Explorer started for a folder would find no desktop and become the shell itself.
//!
//! A small second copy of this program ends WinRust's desktop window and the watcher that would start it again, then waits. When the
//! window closes the pipe to it, by a press on "Switch to desktop" or by ending in whatever way, it starts both again. WinRust's
//! files and settings are not touched. Its bar keeps running: it holds the tray icons of other programs, and runs as administrator.
use crate::shell;
use std::{io::Read, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE}, UI::WindowsAndMessaging::*}, core::{BOOL, w}};
use winrust_common::{launch, proc, reg};

pub const HELPER: &str = "--rest-desktop";
const WATCHER: &str = "rs-shell.exe";
const WATCHER_TASK: &str = "rs-overlay";
const NO_WINDOW: u32 = 0x0800_0000;
/// So long the window has to be up first: switching back and forth quickly stops nothing.
const SETTLE: Duration = Duration::from_secs(5);
/// After a try that ended by itself (something was being copied, the sign-in was not over).
const AGAIN: Duration = Duration::from_secs(60);

// ---------- the window's side ----------

#[derive(Default)]
pub struct Rest { helper: Option<Child>, tried: Option<Instant>, since: Option<Instant> }

impl Rest {
    /// Called every second. `wanted`: the switch is on and Gaming Desktop is on the screen.
    pub fn tick(&mut self, wanted: bool) {
        if let Some(h) = &mut self.helper && h.try_wait().is_ok_and(|e| e.is_some()) { self.helper = None }
        if !wanted { self.wake(); return }
        let since = *self.since.get_or_insert_with(Instant::now);
        if self.helper.is_some() || since.elapsed() < SETTLE || self.tried.is_some_and(|t| t.elapsed() < AGAIN) || !shell::replaces() || resting() || desktop().is_none() { return }
        self.tried = Some(Instant::now());
        let Ok(exe) = std::env::current_exe() else { return };
        self.helper = Command::new(exe).arg(HELPER).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().ok();
    }

    /// Whether `wake` has something to bring back.
    pub fn rests(&self) -> bool { self.helper.is_some() }

    pub fn wake(&mut self) {
        (self.since, self.tried) = (None, None);
        if let Some(mut h) = self.helper.take() {
            drop(h.stdin.take()); // the helper hears this
            std::thread::spawn(move || h.wait());
        }
    }
}

/// A helper is at work: the desktop is on its way back, or will be.
pub fn resting() -> bool { unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\GamingDesktop-Rest")).map(|h| { let _ = CloseHandle(h); }).is_ok() } }

/// WinRust's desktop window.
pub fn desktop() -> Option<HWND> { unsafe { FindWindowW(w!("Progman"), w!("rs-desktop")).ok() } }

pub fn wait_for_desktop(time: Duration) -> bool { until(time, || desktop().is_some()) }

fn until(time: Duration, done: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    loop {
        if done() { return true }
        if t.elapsed() >= time { return false }
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ---------- the helper ----------

/// `--rest-desktop`, started by `Rest::tick`, with a pipe as its input.
pub fn helper() -> i32 {
    let Ok(_one) = (unsafe { CreateMutexW(None, false, w!("Local\\GamingDesktop-Rest")) }) else { return 1 };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS { return 1 }
    let Some((window, watcher)) = desktop().zip(ours(WATCHER)) else { return 1 };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)); }
    let Some(program) = proc::exe_path(pid).map(PathBuf::from) else { return 1 };
    if !signed_in() || busy(pid) || !end(watcher.0) { return 1 }
    let stopped = end(pid);
    if stopped { let _ = std::io::stdin().read(&mut [0u8; 1]); } // until the window is gone or wants the desktop
    if unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 { return 0 }
    if desktop().is_none() { launch::executable_args(&program, &["--desktop"]); }
    // the watcher second: it starts a desktop of its own when it finds none
    wait_for_desktop(Duration::from_secs(5));
    start_watcher(&watcher.1);
    if !wait_for_desktop(Duration::from_secs(5)) { shell::give_desktop() }
    0
}

fn start_watcher(program: &Path) {
    let task = Command::new(launch::system_program("schtasks.exe")).args(["/Run", "/TN", WATCHER_TASK]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status();
    let up = || !proc::pids(WATCHER).is_empty();
    if !(task.is_ok_and(|s| s.success()) && until(Duration::from_secs(5), up)) && !up() { launch::executable_args(program, &["--overlay"]); }
}

/// The one process of this name whose program can be read. More than one: someone else is signed in too, nothing is touched.
fn ours(name: &str) -> Option<(u32, PathBuf)> { match proc::pids(name)[..] { [pid] => Some((pid, proc::exe_path(pid)?.into())), _ => None } }

/// The watcher starts the user's startup programs once in a sign-in and leaves this mark. Ended before that, they would be lost.
fn signed_in() -> bool {
    let mut session = 0;
    let known = unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut session).is_ok() };
    known && reg::exists(&format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{session}\WinRustAutostartDone"), None)
        // it starts them one after another
        && unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } > 120_000
}

/// The desktop shows more than itself: files being copied, a question, a properties window.
fn busy(pid: u32) -> bool {
    struct Look { pid: u32, busy: bool }
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Look) };
        let (mut pid, mut class) = (0, [0u16; 32]);
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == out.pid && IsWindowVisible(h).as_bool() {
                let n = GetClassNameW(h, &mut class).max(0) as usize;
                if !matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW") { out.busy = true }
            }
        }
        true.into()
    }
    let mut l = Look { pid, busy: false };
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&raw mut l as isize)); }
    l.busy
}

/// True once it is gone.
fn end(pid: u32) -> bool {
    proc::kill(pid);
    until(Duration::from_secs(3), || proc::exe_path(pid).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_is_found_ended_and_started_again() {
        let dir = std::env::temp_dir().join(format!("gaming-desktop-rest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("gd-rest-test.exe");
        std::fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
        let start = || Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(NO_WINDOW).spawn().unwrap();
        assert!(ours("gd-rest-test.exe").is_none());
        let mut a = start();
        let (pid, path) = ours("gd-rest-test.exe").unwrap();
        assert_eq!((pid, path.file_name()), (a.id(), exe.file_name()));
        assert!(!busy(pid));
        let mut b = start();
        assert!(ours("gd-rest-test.exe").is_none(), "two of them: left alone");
        b.kill().unwrap();
        b.wait().unwrap();
        drop(a.stdin.take());
        proc::kill(pid);
        a.wait().unwrap();
        assert!(end(pid) && ours("gd-rest-test.exe").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_is_stopped_before_the_window_has_settled_or_when_it_is_not_wanted() {
        let mut r = Rest::default();
        r.tick(true);
        assert!(!r.rests() && r.tried.is_none());
        r.tick(false);
        assert!(r.since.is_none());
    }

    /// What the helper does with its pipe: it lives until the other end is closed.
    #[test]
    fn waking_closes_the_pipe() {
        let child = Command::new("cmd.exe").args(["/c", "set /p x="]).stdin(Stdio::piped()).stdout(Stdio::null()).creation_flags(NO_WINDOW).spawn().unwrap();
        let pid = child.id();
        let mut r = Rest { helper: Some(child), ..Default::default() };
        std::thread::sleep(Duration::from_millis(300));
        assert!(r.rests() && proc::exe_path(pid).is_some());
        r.wake();
        assert!(!r.rests() && until(Duration::from_secs(5), || proc::exe_path(pid).is_none()));
    }

    /// By hand, with the user's consent: the real desktop goes for a moment and comes back.
    #[test]
    #[ignore = "stops the real desktop for some seconds"]
    fn the_real_desktop_rests_and_comes_back() {
        assert!(desktop().is_some() && !resting());
        let exe = std::env::var_os("GD_EXE").expect("GD_EXE = the program to test");
        let mut h = Command::new(exe).arg(HELPER).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().unwrap(); // the desktop inherits what is open here
        let gone = until(Duration::from_secs(10), || desktop().is_none());
        std::thread::sleep(Duration::from_secs(4));
        let stayed = desktop().is_none();
        let t = Instant::now();
        drop(h.stdin.take());
        let back = wait_for_desktop(Duration::from_secs(40));
        println!("gone {gone}, stayed away {stayed}, back {back} after {:?}", t.elapsed());
        h.wait().unwrap();
        assert!(gone && stayed && back && !proc::pids(WATCHER).is_empty());
    }
}
