//! The controller. Moving round the interface reads XInput, and only while one of our windows is in front. The Home button
//! comes from GameInput's callback: Windows calls us, nothing is polled while a game runs or the desktop is in use.
use crate::ui::nav::Dir;
use std::{ffi::c_void, sync::atomic::{AtomicIsize, Ordering::Relaxed}};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        UI::{Input::XboxController::*, WindowsAndMessaging::PostMessageW},
    },
    core::{HRESULT, s, w},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button { Go(Dir), A, B, X, Y, Prev, Next, Menu, View }

const FIRST_REPEAT: u64 = 380;
const REPEAT: u64 = 95;
const DEAD: i16 = 16_000;
const BUTTONS: [(u16, Button); 9] = [(0x1000, Button::A), (0x2000, Button::B), (0x4000, Button::X), (0x8000, Button::Y), (0x0100, Button::Prev), (0x0200, Button::Next), (0x0010, Button::Menu), (0x0020, Button::View), (0, Button::A)];

/// Three bars at most: XInput tells no percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Battery { Wired, Level(u8) }

fn battery_of(kind: BATTERY_TYPE, level: BATTERY_LEVEL) -> Option<Battery> {
    match kind { BATTERY_TYPE_WIRED => Some(Battery::Wired), BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH => Some(Battery::Level(level.0.min(3))), _ => None }
}

/// Turns what the controller says into presses: a button once, a direction again while it is held.
#[derive(Default)]
pub struct Pad { slot: Option<u32>, looked: u64, held: u16, dir: Option<Dir>, again: u64, armed: bool }

impl Pad {
    pub fn connected(&self) -> bool { self.slot.is_some() }

    /// Every button is up again.
    pub fn released(&self) -> bool { self.held == 0 }

    /// None: no controller, or one that does not tell.
    pub fn battery(&self) -> Option<Battery> {
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        (unsafe { XInputGetBatteryInformation(self.slot?, BATTERY_DEVTYPE_GAMEPAD, &mut b) } == 0).then(|| battery_of(b.BatteryType, b.BatteryLevel)).flatten()
    }

    /// Forgets what is held: a button still down when the window comes back (the A that closed a game) is no press.
    pub fn reset(&mut self) { self.armed = false; self.dir = None }

    pub fn read(&mut self, now: u64) -> Vec<Button> {
        let state = |i: u32| { let mut s = XINPUT_STATE::default(); (unsafe { XInputGetState(i, &mut s) } == 0).then_some(s) };
        // asking empty slots is slow, so only every two seconds
        if self.slot.is_none() && (self.looked == 0 || now >= self.looked + 2000) { self.looked = now; self.slot = (0..4).find(|&i| state(i).is_some()) }
        let Some(s) = self.slot.and_then(state) else { self.slot = None; self.held = 0; self.dir = None; return vec![] };
        let g = s.Gamepad;
        self.step(g.wButtons.0, g.sThumbLX, g.sThumbLY, now)
    }

    fn step(&mut self, buttons: u16, x: i16, y: i16, now: u64) -> Vec<Button> {
        let dir = if buttons & 1 != 0 { Some(Dir::Up) } else if buttons & 2 != 0 { Some(Dir::Down) } else if buttons & 4 != 0 { Some(Dir::Left) } else if buttons & 8 != 0 { Some(Dir::Right) }
            else if x.unsigned_abs().max(y.unsigned_abs()) < DEAD as u16 { None }
            else if x.unsigned_abs() > y.unsigned_abs() { Some(if x > 0 { Dir::Right } else { Dir::Left }) } else { Some(if y > 0 { Dir::Up } else { Dir::Down }) };
        if !self.armed {
            self.held = buttons;
            self.armed = buttons == 0 && dir.is_none();
            return vec![];
        }
        let mut out: Vec<Button> = BUTTONS.iter().filter(|(m, _)| *m != 0 && buttons & m != 0 && self.held & m == 0).map(|b| b.1).collect();
        self.held = buttons;
        match dir {
            Some(d) if self.dir != Some(d) => { out.push(Button::Go(d)); self.again = now + FIRST_REPEAT }
            Some(d) if now >= self.again => { out.push(Button::Go(d)); self.again = now + REPEAT }
            _ => {}
        }
        self.dir = dir;
        out
    }
}

// ---------- the Home button ----------

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static MESSAGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const GUIDE: i32 = 1; // GameInputSystemButtonGuide
const EXCLUSIVE_FOREGROUND_INPUT: i32 = 2; // GameInputExclusiveForegroundInput
const EXCLUSIVE_FOREGROUND_GUIDE: i32 = 8; // GameInputExclusiveForegroundGuideButton

/// `IGameInput` as GameInput.h of the Windows SDK lays it out; only the entries used here have types.
#[repr(C)]
struct GameInput { table: *const Table }
#[repr(C)]
struct Table {
    query: *const c_void, add_ref: *const c_void, release: unsafe extern "system" fn(*mut GameInput) -> u32,
    _readings: [*const c_void; 7], // GetCurrentTimestamp .. RegisterDeviceCallback
    register_system_button: unsafe extern "system" fn(*mut GameInput, *mut c_void, i32, *mut c_void, SystemButton, *mut u64) -> HRESULT,
    _layout: *const c_void, _stop: *const c_void,
    unregister: unsafe extern "system" fn(*mut GameInput, u64, u64) -> bool,
    _devices: [*const c_void; 7], // CreateDispatcher .. EnableOemDeviceSupport
    focus_policy: unsafe extern "system" fn(*mut GameInput, i32),
}
type SystemButton = unsafe extern "system" fn(u64, *mut c_void, *mut c_void, u64, i32, i32);
type Create = unsafe extern "system" fn(*mut *mut GameInput) -> HRESULT;

unsafe extern "system" fn pressed(_: u64, _: *mut c_void, _: *mut c_void, _: u64, now: i32, before: i32) {
    // on release: Windows' own long press (turning the controller off) must not open the guide first
    if now & GUIDE == 0 && before & GUIDE != 0 {
        let h = HWND(WINDOW.load(Relaxed) as *mut c_void);
        let _ = unsafe { PostMessageW(Some(h), MESSAGE.load(Relaxed), WPARAM(0), LPARAM(0)) };
    }
}

pub struct Home { input: *mut GameInput, token: u64 }

impl Home {
    /// Posts `message` to `window` when Home is pressed. None: this Windows has no GameInput, the shortcut is left.
    /// While our window is in front the button is ours alone; elsewhere the Game Bar keeps getting it as well.
    pub fn watch(window: HWND, message: u32) -> Option<Home> {
        WINDOW.store(window.0 as isize, Relaxed);
        MESSAGE.store(message, Relaxed);
        unsafe {
            let dll = LoadLibraryExW(w!("GameInput.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let create: Create = std::mem::transmute(GetProcAddress(dll, s!("GameInputCreate"))?);
            let (mut input, mut token) = (std::ptr::null_mut(), 0);
            if create(&mut input).is_err() || input.is_null() { return None }
            let t = &*(*input).table;
            if (t.register_system_button)(input, std::ptr::null_mut(), GUIDE, std::ptr::null_mut(), pressed, &mut token).is_err() { (t.release)(input); return None }
            (t.focus_policy)(input, EXCLUSIVE_FOREGROUND_GUIDE);
            Some(Home { input, token })
        }
    }

    /// While the guide is open and in front, other programs that use GameInput do not see the controller.
    pub fn alone(&self, on: bool) {
        unsafe { ((*(*self.input).table).focus_policy)(self.input, EXCLUSIVE_FOREGROUND_GUIDE | if on { EXCLUSIVE_FOREGROUND_INPUT } else { 0 }) }
    }
}

impl Drop for Home {
    fn drop(&mut self) { unsafe { let t = &*(*self.input).table; (t.unregister)(self.input, self.token, 1_000_000); (t.release)(self.input); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_counts_once_and_a_held_direction_repeats() {
        let mut p = Pad::default();
        assert!(p.step(0x1000, 0, 0, 0).is_empty(), "A was already down when the window came up");
        assert!(p.step(0, 0, 0, 10).is_empty());
        assert_eq!(p.step(0x1000, 0, 0, 20), [Button::A]);
        assert!(!p.released(), "what A chose waits for it to come up");
        assert!(p.step(0x1000, 0, 0, 30).is_empty());
        p.step(0, 0, 0, 40);
        assert!(p.released());
        assert_eq!(p.step(8, 0, 0, 100), [Button::Go(Dir::Right)]);
        assert!(p.step(8, 0, 0, 200).is_empty());
        assert_eq!(p.step(8, 0, 0, 500), [Button::Go(Dir::Right)]);
        assert_eq!(p.step(8, 0, 0, 600), [Button::Go(Dir::Right)]);
        assert_eq!(p.step(2, 0, 0, 601), [Button::Go(Dir::Down)], "a new direction does not wait");
        p.reset();
        assert!(p.step(2, 0, 0, 602).is_empty());
    }

    #[test]
    fn an_unknown_battery_is_not_guessed() {
        assert_eq!(battery_of(BATTERY_TYPE_UNKNOWN, BATTERY_LEVEL_FULL), None);
        assert_eq!(battery_of(BATTERY_TYPE_DISCONNECTED, BATTERY_LEVEL_EMPTY), None);
        assert_eq!(battery_of(BATTERY_TYPE_WIRED, BATTERY_LEVEL_EMPTY), Some(Battery::Wired));
        assert_eq!(battery_of(BATTERY_TYPE_NIMH, BATTERY_LEVEL_LOW), Some(Battery::Level(1)));
    }

    #[test]
    fn the_stick_has_a_dead_zone_and_one_direction() {
        let mut p = Pad { armed: true, ..Default::default() };
        assert!(p.step(0, 9000, -9000, 0).is_empty());
        assert_eq!(p.step(0, 20_000, 32_000, 1), [Button::Go(Dir::Up)]);
        assert_eq!(p.step(0, i16::MIN, 0, 2), [Button::Go(Dir::Left)]);
    }

    #[test]
    fn the_table_matches_the_sdk_header() {
        let p = size_of::<usize>();
        assert_eq!(std::mem::offset_of!(Table, register_system_button), 10 * p);
        assert_eq!(std::mem::offset_of!(Table, unregister), 13 * p);
        assert_eq!(std::mem::offset_of!(Table, focus_policy), 21 * p);
    }
}
