//! The two windows and their loop. Messages only leave an `Event` behind; the loop handles them with everything in hand, so
//! a call that sends us another message (showing a window, a file dialog) never finds the state in use.
//!
//! Nothing runs while nothing can be seen: hidden, or behind a fullscreen game, the loop waits for a message for ever.
mod draw;
mod events;
mod modes;
mod winkey;
mod work;

use crate::{art::Loader, library::Launcher, boost, calmer, closer, gfx::*, library, model::{Game, Launch, now}, perf, rest::{self, Rest}, shell, pad::{Button, Home, Pad}, settings::{self, HOTKEYS, Manual, Settings}, speed, stores, weather::{self, Place}, shot::{apps, scale}, system, updates, ui::{AppRow, Effect, Page, Ui, boost_page::Choices, guide_size, nav::Dir}};
use std::{cell::RefCell, collections::VecDeque, sync::{Arc, OnceLock, atomic::{AtomicBool, Ordering::Relaxed}, mpsc}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromWindow, ValidateRect},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Accessibility::{HWINEVENTHOOK, SetWinEventHook}, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH}, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};
use events::{EVENTS, Event, MAIN, front, proc, wake};
use winrust_common::fg;

const CLASS: PCWSTR = w!("GamingDesktopMain");
const GUIDE_CLASS: PCWSTR = w!("GamingDesktopGuide");
/// Another start of the program: its command is in wParam. Pictures, scans and launches that finished on their threads.
const COMMAND: u32 = WM_APP + 1;
const WAKE: u32 = WM_APP + 2;
const HOME: u32 = WM_APP + 3;
const WIN_KEY: u32 = WM_APP + 4;
const TICK: Duration = Duration::from_secs(1);
/// Behind another program: how often to look whether it is a fullscreen game.
const LOOK: Duration = Duration::from_secs(2);
/// After sign-in the desktop below starts as well and would take the front.
const ARRIVAL: Duration = Duration::from_secs(30);

struct Found { games: Vec<Game>, apps: Vec<AppRow>, pins: Vec<system::Pin>, launchers: Vec<Launcher> }
/// What the taskbar's right side shows.
#[derive(PartialEq)]
struct Status { sound: [system::Sound; 2], net: system::Net }
enum Result_ { Found(Found), Started { name: String, ok: bool }, Update(updates::Msg), Perf(perf::Sample), Speed(speed::Msg), Boost(boost::Msg), Choices(Choices), Weather(Place, Option<weather::Now>), Cities(String, Option<Vec<Place>>), Closed(closer::Report), Offers(stores::Answer), Status(Status) }

struct Host {
    main: HWND, guide: HWND, gfx: Gfx, surface: Option<Surface>, guide_surface: Option<Surface>, ui: Ui, pad: Pad, home: Option<Home>,
    gaming: bool, guide_open: bool, front: bool, asleep: bool, dirty: bool, before: isize, ticked: Instant, asked: Option<Instant>, looked: Instant, down: Option<(f32, f32, bool)>,
    send: mpsc::Sender<Result_>, results: mpsc::Receiver<Result_>, cancel: Arc<AtomicBool>, stop_speed: Arc<AtomicBool>, stop_boost: Arc<AtomicBool>, quit: bool, rest: Rest, monitor: perf::Monitor,
    /// Started by Windows as the shell, and since when.
    arrived: Option<Instant>,
    /// The guide was opened over a fullscreen game.
    over_game: bool,
    /// Chosen in the guide, carried out once the button is up: the game must not get the focus with the button still down.
    later: Vec<Effect>,
    win_key: Option<winkey::WinKey>,
}

/// Brings the running window to the front. Not with `run`: that takes the mark of the running program, and `--shell`, which lives on,
/// would keep it. After a crash no new window could start.
pub fn raise() {
    let Ok(h) = (unsafe { FindWindowW(CLASS, None) }) else { return };
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); let _ = PostMessageW(Some(h), COMMAND, WPARAM(0), LPARAM(0)); }
}

pub fn run(command: usize, session: bool) -> i32 {
    unsafe {
        let one = CreateMutexW(None, false, w!("Local\\GamingDesktop-Gaming"));
        if one.is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
            // the running one may take the front: we were started by a person and pass that right on
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            for _ in 0..40 {
                if let Ok(h) = FindWindowW(CLASS, None) { return PostMessageW(Some(h), COMMAND, WPARAM(command), LPARAM(0)).is_err() as i32 }
                std::thread::sleep(Duration::from_millis(50)); // it is only just starting
            }
            return 1;
        }
        if command == 4 { return 0 }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        calmer::end(); // an earlier start may have been cut off in Gaming Mode
        let code = match Host::new().and_then(|mut h| { if session { h.arrived = Some(Instant::now()); h.appear() } else { h.command(command) } h.run() }) {
            Ok(()) => 0,
            Err(_) if session => 1, // `--shell` starts it again, and says so when that does not help
            Err(e) => { MessageBoxW(None, &HSTRING::from(format!("Gaming Desktop could not start.\n\n{e}")), w!("Gaming Desktop"), MB_ICONERROR); 1 }
        };
        calmer::end();
        code
    }
}

/// A key that chooses or goes back in the guide is still held.
fn keys_down() -> bool { [VK_RETURN, VK_ESCAPE].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0) }

fn screen(m: HMONITOR) -> RECT {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { let _ = GetMonitorInfoW(m, &mut i); }
    i.rcMonitor
}

impl Host {
    fn new() -> windows::core::Result<Host> {
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            for class in [CLASS, GUIDE_CLASS] {
                let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(), ..Default::default() };
                if RegisterClassW(&c) == 0 { return Err(windows::core::Error::from_thread()) }
            }
            let r = screen(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY));
            let main = CreateWindowExW(WS_EX_APPWINDOW, CLASS, w!("Gaming Desktop"), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst), None)?;
            let _ = MAIN.set(main.0 as isize);
            let guide = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, GUIDE_CLASS, w!("Guide"), WS_POPUP, 0, 0, 10, 10, None, None, Some(inst), None)?;
            let s = Settings::load(&settings::file());
            let loader = Loader::new(s.download_art, wake);
            let (send, results) = mpsc::channel();
            let told = send.clone();
            let monitor = perf::Monitor::new(Arc::new(move |m| { let _ = told.send(Result_::Perf(m)); wake(); }));
            let mut h = Host {
                main, guide, gfx: Gfx::new()?, surface: None, guide_surface: None, ui: Ui::new(s, loader), pad: Pad::default(), home: None, gaming: false, guide_open: false, front: false, asleep: false,
                dirty: true, before: 0, ticked: Instant::now(), asked: None, looked: Instant::now(), down: None, send, results, cancel: Default::default(), stop_speed: Default::default(), stop_boost: Default::default(), quit: false, rest: Rest::default(), monitor, arrived: None, over_game: false, later: vec![], win_key: None,
            };
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            h.ui.replaces = shell::replaces();
            h.ui.user = crate::person::person();
            h.watch_home();
            h.hotkey();
            h.scan();
            Ok(h)
        }
    }

    fn run(&mut self) -> windows::core::Result<()> {
        let mut msg = MSG::default();
        while !self.quit {
            let wait = self.patience();
            unsafe {
                if wait > 0 { MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
            }
            while let Some(e) = EVENTS.with_borrow_mut(VecDeque::pop_front) { self.event(e) }
            while let Ok(r) = self.results.try_recv() { self.finished(r) }
            self.tick();
            self.shop();
            self.monitor.watch(((self.gaming && !self.asleep) || self.guide_open) && self.ui.shows_load());
            if (self.gaming && !self.asleep) || self.guide_open { self.paint()? }
        }
        self.save();
        Ok(())
    }

    fn arriving(&self) -> bool { self.arrived.is_some_and(|t| t.elapsed() < ARRIVAL) }

    /// How long nothing will happen by itself, in milliseconds.
    fn patience(&self) -> u32 {
        let seen = (self.gaming && !self.asleep) || self.guide_open;
        if !seen { return u32::MAX }
        if self.ui.moving() || self.dirty { return 0 }
        if (self.front || self.guide_open) && self.pad.connected() { return 12 }
        if self.front || self.guide_open || self.arriving() { return 250 }
        // until the next look whether a game is in front
        LOOK.saturating_sub(self.looked.elapsed()).as_millis() as u32 + 1
    }

    fn event(&mut self, e: Event) {
        let k = |g: bool, s: &Host| s.scale(g);
        match e {
            Event::Command(c) => self.command(c),
            Event::Home => if self.ui.s.guide_button { self.toggle_guide() },
            Event::WinKey => if self.front && !self.guide_open { self.ui.keys = true; self.ui.windows_key(); self.dirty = true },
            Event::Wake | Event::Changed => self.dirty = true,
            Event::Move(x, y, g) => { let k = k(g, self); if self.ui.point(x / k, y / k, g) { self.dirty = true }; if !g { let e = self.ui.drag(x / k); self.carry_out(e) } }
            // beside the open guide: only closes it
            Event::Down(_, _, false) if self.guide_open => self.close_guide(true),
            Event::Down(x, y, g) => {
                let k = k(g, self);
                if !g && self.ui.grab(x / k, y / k) { let e = self.ui.drag(x / k); self.carry_out(e) } else { self.down = Some((x, y, g)) }
            }
            Event::Up(_) if self.ui.drop_slider() => {}
            Event::Up(g) => if let Some((x, y, was)) = self.down.take() && was == g { let k = k(g, self); let e = self.ui.click(x / k, y / k, g); self.dirty = true; self.carry_out(e) },
            Event::Options(_, _, true) => {}
            Event::Options(..) if self.guide_open => self.close_guide(true),
            Event::Options(x, y, _) => { let k = k(false, self); self.ui.right_click(x / k, y / k); self.dirty = true }
            Event::Leave => if self.ui.point(-1.0, -1.0, false) { self.dirty = true },
            Event::Wheel(by, false) if let Some(mic) = self.ui.slider_under() => { let e = self.ui.turn(mic, if by > 0.0 { 2 } else { -2 }); self.carry_out(e) }
            Event::Wheel(by, side) => { self.ui.wheel(by * 130.0, side); self.dirty = true }
            Event::Char(c) => if self.front && !self.guide_open { self.ui.typed(c); self.dirty = true },
            Event::Key(vk) => self.key(vk),
            Event::Active(on, guide) => self.active(on, guide),
            Event::Screen => {
                if self.gaming { self.fit() }
                if self.guide_open { self.place_guide() }
            }
            Event::Front => if self.gaming && self.asleep && !system::game_in_front() { self.asleep = false; self.dirty = true },
            // not by us: without this it would be on the screen and asleep
            Event::Shown => if !self.gaming && unsafe { IsWindowVisible(self.main) }.as_bool() { self.appear() },
            Event::Quit => self.quit = true,
        }
    }

    fn key(&mut self, vk: u16) {
        let b = match VIRTUAL_KEY(vk) {
            VK_LEFT => Button::Go(Dir::Left), VK_RIGHT => Button::Go(Dir::Right), VK_UP => Button::Go(Dir::Up), VK_DOWN => Button::Go(Dir::Down),
            VK_RETURN => Button::A, VK_ESCAPE | VK_BROWSER_BACK => Button::B,
            VK_NEXT => { self.ui.wheel(-700.0, false); self.dirty = true; return }
            VK_PRIOR => { self.ui.wheel(700.0, false); self.dirty = true; return }
            VK_F5 => return self.scan(),
            VK_APPS => Button::Menu,
            VK_TAB => if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { Button::Prev } else { Button::Next },
            _ => return,
        };
        self.ui.keys = true;
        self.press(b);
    }

    fn press(&mut self, b: Button) {
        let e = self.ui.button_pressed(b, self.guide_open);
        self.dirty = true;
        if self.guide_open { self.later.extend(e) } else { self.carry_out(e) }
    }

    fn active(&mut self, on: bool, guide: bool) {
        self.pad.reset();
        self.dirty = true;
        if guide { if !on && self.guide_open { self.close_guide(false) } return }
        self.front = on;
        self.win_key = None; // the old one goes first
        if on { self.win_key = winkey::WinKey::new() }
        self.looked = Instant::now();
        if on { self.asleep = false; self.ui.drives = system::drives(); self.ui.windows = system::windows(); self.ui.clock = system::clock() }
    }

    fn tick(&mut self) {
        let seen = (self.gaming && !self.asleep) || self.guide_open;
        if !seen { return }
        if self.gaming && !self.front && !self.guide_open && self.arriving() && system::desktop_in_front() { fg::force(self.main.0.cast()) }
        if self.front || self.guide_open {
            let was = self.pad.connected();
            let t = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
            let pressed = self.pad.read(t);
            // behind the lock screen the controller must not start anything
            if !pressed.is_empty() && !system::locked() { for b in pressed { self.ui.keys = false; self.press(b) } }
            if was != self.pad.connected() { self.ui.controller = self.pad.connected(); self.ui.battery = self.pad.battery(); self.dirty = true }
            if !self.later.is_empty() && self.pad.released() && !keys_down() { let e = std::mem::take(&mut self.later); self.carry_out(e) }
        } else if self.looked.elapsed() >= LOOK {
            // behind another program: once that is a fullscreen game, give everything back and stop
            self.looked = Instant::now();
            // not at once: some windows take the front for a blink
            self.ui.dismiss_bar();
            self.dirty = true;
            if system::game_in_front() { self.sleep(); return }
        }
        if self.ticked.elapsed() >= TICK {
            self.ticked = Instant::now();
            let (clock, wins) = (system::clock(), system::windows());
            let battery = self.pad.battery();
            if battery != self.ui.battery { self.ui.battery = battery; self.dirty = true }
            if clock != self.ui.clock || wins != self.ui.windows || self.ui.waiting() { self.dirty = true }
            (self.ui.clock, self.ui.windows) = (clock, wins);
            self.rest.tick(self.gaming && self.ui.s.rest_desktop);
            if self.gaming && let Some(p) = self.ui.weather_due() {
                let send = self.send.clone();
                std::thread::spawn(move || { let n = weather::now(&p); let _ = send.send(Result_::Weather(p, n)); wake(); });
            }
            if self.gaming && self.asked.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) { self.status() }
        }
    }

    /// Level and mute as Windows has them now.
    fn hear(&mut self, mic: bool) {
        let s = &mut self.ui.sound[mic as usize];
        (s.level, s.muted) = system::volume(mic);
        self.dirty = true;
    }

    /// Volume and network, read beside the window: a sound device or a network that is just changing can take its time.
    fn status(&mut self) {
        self.asked = Some(Instant::now());
        let (send, old) = (self.send.clone(), Status { sound: self.ui.sound.clone(), net: self.ui.net });
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let new = Status { sound: [system::sound(false), system::sound(true)], net: system::network() };
            if new != old { let _ = send.send(Result_::Status(new)); wake() }
        });
    }

    fn sleep(&mut self) { self.stop_speed(); self.asleep = true; self.release() }

    /// The pictures and the screen buffers go back to Windows; the next frame makes them again.
    fn release(&mut self) {
        self.ui.drop_pictures();
        self.surface = None;
        self.guide_surface = None;
        self.gfx.trim();
    }
}
