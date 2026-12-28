//! What the interface asks Windows: drives, open windows, the time, the volume, and whether a game has the screen.
use crate::model::Launch;
use std::path::Path;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        Graphics::{Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow}},
        Media::Audio::Endpoints::IAudioEndpointVolume,
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
        System::{Com::CLSCTX_ALL, SystemInformation::GetLocalTime},
        UI::{Shell::{QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState}, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING},
};
use winrust_common::{launch, proc, window_list};

pub struct Drive { pub name: String, pub free: u64, pub total: u64 }

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask >> i & 1 == 1).filter_map(|i| {
        let name = format!("{}:", (b'A' + i) as char);
        let root = HSTRING::from(format!("{name}\\"));
        let (mut free, mut total) = (0, 0);
        const FIXED: u32 = 3;
        unsafe { if GetDriveTypeW(&root) != FIXED || GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).is_err() { return None } }
        (total > 0).then_some(Drive { name, free, total })
    }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win { pub hwnd: isize, pub title: String, pub exe: String }

/// The open windows a taskbar would show, by WinRust's own rules.
pub fn windows() -> Vec<Win> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Vec<Win>) };
        unsafe {
            let (ex, style) = (GetWindowLongW(h, GWL_EXSTYLE) as u32, GetWindowLongW(h, GWL_STYLE) as u32);
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            if !IsWindowVisible(h).as_bool() || cloaked != 0 || !window_list::app_style(ex) || !window_list::owner_allows(owned, ex) || !window_list::listed(GetWindowTextLengthW(h) > 0, ex, style) { return true.into() }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == std::process::id() { return true.into() }
            let mut t = [0u16; 200];
            let n = GetWindowTextW(h, &mut t).max(0) as usize;
            let Some(exe) = proc::exe_path(pid) else { return true.into() };
            // the shells' own surfaces: the desktop is a window like any other to EnumWindows
            let mut class = [0u16; 32];
            let c = GetClassNameW(h, &mut class).max(0) as usize;
            if !matches!(String::from_utf16_lossy(&class[..c]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") { out.push(Win { hwnd: h.0 as isize, title: String::from_utf16_lossy(&t[..n]), exe }) }
        }
        true.into()
    }
    let mut out: Vec<Win> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&raw mut out as isize)); }
    out
}

pub fn clock() -> (String, String) {
    let t = unsafe { GetLocalTime() };
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    (format!("{:02}:{:02}", t.wHour, t.wMinute), format!("{} {} {}", DAYS[t.wDayOfWeek as usize % 7], t.wDay, MONTHS[(t.wMonth as usize).clamp(1, 12) - 1]))
}

fn volume_control() -> Option<IAudioEndpointVolume> { unsafe { winrust_common::audio::default_device(false)?.Activate(CLSCTX_ALL, None).ok() } }
/// 0 to 100, None without a playback device.
pub fn volume() -> Option<i32> { unsafe { volume_control()?.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.0).round() as i32) } }
pub fn change_volume(by: i32) -> Option<i32> {
    let (c, v) = (volume_control()?, (volume()? + by).clamp(0, 100));
    unsafe { c.SetMasterVolumeLevelScalar(v as f32 / 100.0, std::ptr::null()).ok()?; if v > 0 { let _ = c.SetMute(false, std::ptr::null()); } }
    Some(v)
}

/// A fullscreen program other than ours is in front. Nothing of ours may take the focus from it.
pub fn game_in_front() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() { return false }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() || h == GetShellWindow() { return false }
        if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE) { return true }
        let mut class = [0u16; 32];
        let n = GetClassNameW(h, &mut class).max(0) as usize;
        if matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW") { return false }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut r = RECT::default();
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
        GetWindowRect(h, &mut r).is_ok() && covers(r, m.rcMonitor, GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0)
    }
}

/// A maximized window reaches past the screen's edges as well, but keeps its caption.
fn covers(w: RECT, m: RECT, caption: bool) -> bool { !caption && w.left <= m.left && w.top <= m.top && w.right >= m.right && w.bottom >= m.bottom }

/// Starts something with the desktop user's normal rights, also when we run as administrator. False = it did not start.
pub fn start(l: &Launch) -> bool {
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); } // the game may come to the front: the user just asked for it
    match l {
        Launch::Exe { path, args } => path.is_file() && launch::executable_args(path, &args.iter().map(String::as_str).collect::<Vec<_>>()),
        Launch::App(id) => winrust_common::apps::activate(id),
        Launch::Open(what) => launch::program(what),
    }
}

/// Opens a folder in the file manager of the traditional desktop: this build's, else the installed WinRust's, else Windows'.
pub fn open_folder(dir: &Path) -> bool {
    let pf = std::path::PathBuf::from(launch::program_files_dir());
    let own = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("gd-rust-explorer.exe")));
    let files = own.into_iter().chain([pf.join(r"rust-explorer\rust-explorer.exe"), launch::system_program("explorer.exe").into()]).find(|p| p.is_file());
    dir.is_dir() && files.is_some_and(|f| launch::executable_args(&f, &[&dir.display().to_string()]))
}

pub fn show_window(hwnd: isize) {
    let h = HWND(hwnd as *mut _);
    unsafe { if !IsWindow(Some(h)).as_bool() { return } }
    if unsafe { IsIconic(h) }.as_bool() { winrust_common::fg::force_restore(h.0.cast()) } else { winrust_common::fg::force(h.0.cast()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_maximized_window_is_no_game() {
        let r = |l, t, r, b| RECT { left: l, top: t, right: r, bottom: b };
        let m = r(0, 0, 3840, 2160);
        assert!(covers(m, m, false));
        assert!(!covers(r(-8, -8, 3848, 2168), m, true));
        assert!(!covers(r(0, 0, 3840, 2100), m, false));
        assert!(covers(r(-1920, 0, 0, 1080), r(-1920, 0, 0, 1080), false), "a screen to the left has negative places");
    }

    #[test]
    fn this_pc_has_a_drive_and_a_clock() {
        assert!(drives().iter().any(|d| d.total >= d.free && d.name == "C:"));
        assert_eq!(clock().0.len(), 5);
    }
}
