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
use winrust_common::{audio, launch, power::Action, proc, window_list};

/// Without force, like Windows' own menu: a program with unsaved work can still hold it up.
pub fn turn_off() -> bool { shutdown(Action::ShutDown) }
pub fn sign_out() -> bool { shutdown(Action::SignOut) }
/// Comes back when the PC wakes up: not on the window's thread.
pub fn sleep() -> bool { Action::Sleep.run().is_ok() }

fn shutdown(what: Action) -> bool {
    use std::os::windows::process::CommandExt;
    let args = what.shutdown_args().unwrap_or_default();
    std::process::Command::new(launch::system_program("shutdown.exe")).args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
}

pub fn lock() -> bool { unsafe { windows::Win32::System::Shutdown::LockWorkStation().is_ok() } }

/// The lock screen or a permission prompt has the screen: Windows does not let us open the desktop that gets the input.
pub fn locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS).map(|d| { let _ = CloseDesktop(d); }).is_err() }
}

/// Out of the way, for the desktop; the game goes on running.
pub fn minimize(hwnd: isize) { unsafe { let _ = ShowWindowAsync(HWND(hwnd as *mut _), SW_MINIMIZE); } }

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
    let windows = |name: &str| winrust_common::reg::get_text(r"HKCU\Control Panel\International", name).unwrap_or_default();
    (time_text(t.wHour, t.wMinute, &windows("sShortTime")), date_text(DAYS[t.wDayOfWeek as usize % 7], t.wDay, MONTHS[(t.wMonth as usize).clamp(1, 12) - 1], &windows("sShortDate")))
}

/// 12 or 24 hours, and the month or the day first, as Windows is set.
fn time_text(h: u16, m: u16, pattern: &str) -> String { if pattern.contains('h') { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}:{m:02}") } }
fn date_text(day: &str, d: u16, month: &str, pattern: &str) -> String { if pattern.starts_with('M') { format!("{day}, {month} {d}") } else { format!("{day} {d} {month}") } }

#[derive(Clone, Debug, PartialEq)]
pub struct Device { pub id: String, pub name: String, pub default: bool }
/// Playback or the microphone. `level` is 0 to 100, None without a device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound { pub level: Option<i32>, pub muted: bool, pub devices: Vec<Device> }

fn volume_control(mic: bool) -> Option<IAudioEndpointVolume> { unsafe { audio::default_device(mic)?.Activate(CLSCTX_ALL, None).ok() } }
/// The level and mute of the device in use.
pub fn volume(mic: bool) -> (Option<i32>, bool) {
    let Some(c) = volume_control(mic) else { return (None, false) };
    unsafe { (c.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.0).round() as i32), c.GetMute().is_ok_and(|m| m.as_bool())) }
}
pub fn sound(mic: bool) -> Sound {
    let (level, muted) = volume(mic);
    Sound { level, muted, devices: audio::devices(mic).into_iter().map(|d| Device { id: d.id, name: d.name, default: d.default }).collect() }
}
/// Turning up the speakers also ends mute; a muted microphone stays muted until it is switched on itself.
pub fn set_volume(mic: bool, to: i32) {
    let Some(c) = volume_control(mic) else { return };
    unsafe { let _ = c.SetMasterVolumeLevelScalar(to.clamp(0, 100) as f32 / 100.0, std::ptr::null()); if to > 0 && !mic { let _ = c.SetMute(false, std::ptr::null()); } }
}
pub fn toggle_mute(mic: bool) { if let Some(c) = volume_control(mic) { unsafe { if let Ok(m) = c.GetMute() { let _ = c.SetMute(!m.as_bool(), std::ptr::null()); } } } }
pub use audio::set_default as use_device;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Net { Cable, /// Signal bars, 0 to 5.
    Wifi(u8), Limited, #[default] None }

/// The connection the internet goes through, by Windows' own verdict.
pub fn network() -> Net {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return Net::None };
    match p.GetNetworkConnectivityLevel() {
        Ok(NetworkConnectivityLevel::None) => Net::None,
        Ok(NetworkConnectivityLevel::LocalAccess) => Net::Limited,
        _ if p.IsWlanConnectionProfile().unwrap_or(false) => Net::Wifi(p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4)),
        _ => Net::Cable,
    }
}

/// An app pinned to the Windows taskbar. `exe` tells which windows are its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin { pub name: String, pub row: String, pub icon: String, pub exe: String, pub what: Launch }

/// The shortcuts Windows keeps for its taskbar, in the taskbar's order. Only read. Needs COM.
pub fn pins() -> Vec<Pin> {
    let Some(data) = std::env::var_os("APPDATA") else { return vec![] };
    let dir = Path::new(&data).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let list = taskband();
    let place = |f: &Path| {
        let name: Vec<u8> = f.file_name().unwrap_or_default().to_string_lossy().encode_utf16().flat_map(u16::to_le_bytes).collect();
        list.windows(name.len()).position(|w| w == name).unwrap_or(usize::MAX)
    };
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    files.sort();
    files.sort_by_cached_key(|f| place(f));
    files.iter().map(|f| {
        let (name, row) = (f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), f.to_string_lossy().into_owned());
        let exe = target(f).unwrap_or_default();
        let manager = if exe.is_empty() { name == "File Explorer" } else { exe.to_lowercase().ends_with(r"\explorer.exe") };
        match file_manager().filter(|_| manager) {
            Some(path) => { let exe = path.to_string_lossy().into_owned(); Pin { name, row, icon: exe.clone(), exe, what: Launch::Exe { path, args: vec![] } } }
            None => Pin { name, icon: row.clone(), what: Launch::Open(row.clone()), row, exe },
        }
    }).collect()
}

/// Windows' list of taskbar pins: shortcuts one after the other, each with its file's name inside.
fn taskband() -> Vec<u8> {
    use windows::{Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW}, core::w};
    let read = |to: Option<*mut core::ffi::c_void>, n: &mut u32| unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband"), w!("FavoritesResolve"), RRF_RT_REG_BINARY, None, to, Some(n)) }.is_ok();
    let mut n = 0;
    if !read(None, &mut n) { return vec![] }
    let mut v = vec![0u8; n as usize];
    if !read(Some(v.as_mut_ptr().cast()), &mut n) { return vec![] }
    v.truncate(n as usize);
    v
}

/// The program a shortcut starts.
fn target(lnk: &Path) -> Option<String> {
    use windows::{Win32::{System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ}, UI::Shell::{IShellLinkW, ShellLink}}, core::Interface};
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        Some(String::from_utf16_lossy(&b[..n])).filter(|s| !s.is_empty())
    }
}

/// A fullscreen program other than ours is in front. Nothing of ours may take the focus from it.
pub fn game_in_front() -> bool { fullscreen_game().is_some() }

/// Nothing, or only the desktop and its taskbar, is in front.
pub fn desktop_in_front() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        let mut class = [0u16; 32];
        let n = if h.is_invalid() { 0 } else { GetClassNameW(h, &mut class).max(0) as usize };
        matches!(String::from_utf16_lossy(&class[..n]).as_str(), "" | "Progman" | "WorkerW" | "Shell_TrayWnd")
    }
}

/// Its process.
fn fullscreen_game() -> Option<u32> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() { return None }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() || h == GetShellWindow() { return None }
        if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE) { return Some(pid) }
        let mut class = [0u16; 32];
        let n = GetClassNameW(h, &mut class).max(0) as usize;
        if matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW") { return None }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut r = RECT::default();
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
        (GetWindowRect(h, &mut r).is_ok() && covers(r, m.rcMonitor, GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0)).then_some(pid)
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

/// The file manager of the traditional desktop: this build's, else the installed WinRust's, else Windows'.
fn file_manager() -> Option<std::path::PathBuf> {
    let pf = std::path::PathBuf::from(launch::program_files_dir());
    let own = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("gd-rust-explorer.exe")));
    own.into_iter().chain([pf.join(r"rust-explorer\rust-explorer.exe"), launch::system_program("explorer.exe").into()]).find(|p| p.is_file())
}

pub fn open_folder(dir: &Path) -> bool {
    dir.is_dir() && file_manager().is_some_and(|f| launch::executable_args(&f, &[&dir.display().to_string()]))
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
    fn the_pins_and_the_network_can_be_read() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let net = network();
        let (net_took, p) = (t.elapsed(), pins());
        eprintln!("{net:?} in {net_took:?}, {p:#?}");
        let t = std::time::Instant::now();
        let s = [sound(false), sound(true)];
        eprintln!("{s:#?} in {:?}", t.elapsed());
        assert!(s.iter().all(|s| s.level.is_none_or(|l| (0..=100).contains(&l)) && s.devices.iter().filter(|d| d.default).count() <= 1));
        assert!(p.iter().all(|p| !p.name.is_empty() && !p.icon.is_empty()));
    }

    /// Changes the real volume by one percent and puts it back; mute and the device are only set to what they are.
    #[test]
    #[ignore]
    fn the_volume_obeys_and_is_put_back() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        for mic in [false, true] {
            let was = sound(mic);
            let Some(v) = was.level else { continue };
            let to = if v > 0 { v - 1 } else { 1 };
            if was.muted && !mic { continue }
            set_volume(mic, to);
            let now = volume(mic).0;
            set_volume(mic, v);
            assert_eq!((now, sound(mic)), (Some(to), was), "microphone: {mic}");
        }
    }

    #[test]
    fn this_pc_has_a_drive_and_a_clock() {
        assert!(drives().iter().any(|d| d.total >= d.free && d.name == "C:"));
        assert!(clock().0.contains(':'));
        assert_eq!([0, 9, 12, 23].map(|h| time_text(h, 5, "h:mm tt")), ["12:05 AM", "9:05 AM", "12:05 PM", "11:05 PM"]);
        assert_eq!((time_text(9, 5, "HH:mm"), time_text(23, 5, "")), ("09:05".into(), "23:05".into()));
        assert_eq!((date_text("Mon", 28, "Dec", "M/d/yyyy"), date_text("Mon", 28, "Dec", "dd.MM.yyyy")), ("Mon, Dec 28".into(), "Mon 28 Dec".into()));
    }
}
