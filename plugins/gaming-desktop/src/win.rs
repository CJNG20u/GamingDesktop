//! The two windows and their loop. Messages only leave an `Event` behind; the loop handles them with everything in hand, so
//! a call that sends us another message (showing a window, a file dialog) never finds the state in use.
//!
//! Nothing runs while nothing can be seen: hidden, or behind a fullscreen game, the loop waits for a message for ever.
use crate::{art::Loader, boost, calmer, closer, gfx::*, library, model::{Game, Launch, now}, perf, rest::{self, Rest}, shell, pad::{Button, Home, Pad}, settings::{self, HOTKEYS, Manual, Settings}, speed, stores, weather::{self, Place}, shot::{apps, scale}, system, updates, ui::{AppRow, Effect, Page, Ui, boost_page::Choices, guide_size, nav::Dir}};
use std::{cell::RefCell, collections::VecDeque, sync::{Arc, OnceLock, atomic::{AtomicBool, Ordering::Relaxed}, mpsc}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute}, Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromWindow, ValidateRect}},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Accessibility::{HWINEVENTHOOK, SetWinEventHook}, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH}, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};
use winrust_common::fg;

const CLASS: PCWSTR = w!("GamingDesktopMain");
const GUIDE_CLASS: PCWSTR = w!("GamingDesktopGuide");
/// Another start of the program: its command is in wParam. Pictures, scans and launches that finished on their threads.
const COMMAND: u32 = WM_APP + 1;
const WAKE: u32 = WM_APP + 2;
const HOME: u32 = WM_APP + 3;
const TICK: Duration = Duration::from_secs(1);
/// After sign-in the desktop below starts as well and would take the front.
const ARRIVAL: Duration = Duration::from_secs(30);

enum Event { Command(usize), Wake, Home, Key(u16), Char(char), Move(f32, f32, bool), Down(f32, f32, bool), Up(bool), Leave, Wheel(f32, bool), Active(bool, bool), Changed, Front, Quit, Screen }
thread_local! { static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) }; }
static MAIN: OnceLock<isize> = OnceLock::new();

fn push(e: Event) { EVENTS.with_borrow_mut(|q| q.push_back(e)) }
/// From any thread.
fn wake() { if let Some(h) = MAIN.get() { let _ = unsafe { PostMessageW(Some(HWND(*h as _)), WAKE, WPARAM(0), LPARAM(0)) }; } }

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let guide = MAIN.get().is_some_and(|x| *x != h.0 as isize);
    let at = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    match m {
        COMMAND => push(Event::Command(wp.0)),
        WAKE => push(Event::Wake),
        HOME => push(Event::Home),
        WM_HOTKEY => push(Event::Command(3)),
        WM_KEYDOWN => push(Event::Key(wp.0 as u16)),
        WM_CHAR => { if let Some(c) = char::from_u32(wp.0 as u32) { push(Event::Char(c)) } }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut t) };
            push(Event::Move(at().0, at().1, guide));
        }
        windows::Win32::UI::Controls::WM_MOUSELEAVE if !guide => push(Event::Leave),
        WM_LBUTTONDOWN => push(Event::Down(at().0, at().1, guide)),
        WM_LBUTTONUP => push(Event::Up(guide)),
        WM_MOUSEWHEEL => push(Event::Wheel((wp.0 >> 16) as i16 as f32 / 120.0, wp.0 & 4 != 0)), // MK_SHIFT
        WM_MOUSEHWHEEL => push(Event::Wheel(-((wp.0 >> 16) as i16 as f32) / 120.0, true)),
        WM_XBUTTONUP => push(Event::Key(VK_BROWSER_BACK.0)),
        WM_ACTIVATE => { push(Event::Active(wp.0 & 0xffff != 0, guide)); return LRESULT(0) }
        WM_MOUSEACTIVATE if guide => return LRESULT(MA_NOACTIVATE as isize),
        WM_DEVICECHANGE => push(Event::Changed),
        WM_DISPLAYCHANGE | WM_DPICHANGED => push(Event::Screen),
        WM_CLOSE => { if guide { push(Event::Key(VK_ESCAPE.0)) } else { push(Event::Quit) } return LRESULT(0) }
        WM_ENDSESSION if wp.0 != 0 => push(Event::Quit),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => { let _ = unsafe { ValidateRect(Some(h), None) }; push(Event::Changed); return LRESULT(0) }
        fg::WM_FORCE => unsafe { let _ = SetForegroundWindow(h); },
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

/// Another window came to the front. Told by Windows, so a sleeping window needs no timer to notice that the game is over.
unsafe extern "system" fn front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { push(Event::Front) }

struct Found { games: Vec<Game>, apps: Vec<AppRow>, pins: Vec<system::Pin> }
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
            let guide = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, GUIDE_CLASS, w!("Guide"), WS_POPUP, 0, 0, 10, 10, None, None, Some(inst), None)?;
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(guide, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
            let s = Settings::load(&settings::file());
            let loader = Loader::new(s.download_art, wake);
            let (send, results) = mpsc::channel();
            let told = send.clone();
            let monitor = perf::Monitor::new(Arc::new(move |m| { let _ = told.send(Result_::Perf(m)); wake(); }));
            let mut h = Host {
                main, guide, gfx: Gfx::new()?, surface: None, guide_surface: None, ui: Ui::new(s, loader), pad: Pad::default(), home: None, gaming: false, guide_open: false, front: false, asleep: false,
                dirty: true, before: 0, ticked: Instant::now(), asked: None, looked: Instant::now(), down: None, send, results, cancel: Default::default(), stop_speed: Default::default(), stop_boost: Default::default(), quit: false, rest: Rest::default(), monitor, arrived: None,
            };
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            h.ui.replaces = shell::replaces();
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
            self.monitor.watch(self.gaming && !self.asleep);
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
        if self.front || self.guide_open || self.arriving() { 250 } else { 2000 }
    }

    fn event(&mut self, e: Event) {
        let k = |g: bool, s: &Host| s.scale(g);
        match e {
            Event::Command(c) => self.command(c),
            Event::Home => if self.ui.s.guide_button { self.toggle_guide() },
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
            _ => return,
        };
        self.press(b);
    }

    fn press(&mut self, b: Button) {
        let e = self.ui.button_pressed(b, self.guide_open);
        self.dirty = true;
        self.carry_out(e);
    }

    fn active(&mut self, on: bool, guide: bool) {
        self.pad.reset();
        self.dirty = true;
        if guide { if !on && self.guide_open { self.close_guide(false) } return }
        self.front = on;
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
            if !pressed.is_empty() && !system::locked() { for b in pressed { self.press(b) } }
            if was != self.pad.connected() { self.ui.controller = self.pad.connected(); self.dirty = true }
        } else if self.looked.elapsed() >= Duration::from_secs(2) {
            // behind another program: once that is a fullscreen game, give everything back and stop
            self.looked = Instant::now();
            if system::game_in_front() { self.sleep(); return }
        }
        if self.ticked.elapsed() >= TICK {
            self.ticked = Instant::now();
            let (clock, wins) = (system::clock(), system::windows());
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

    // ---------- drawing ----------

    fn size(&self) -> (u32, u32) { let mut r = RECT::default(); unsafe { let _ = GetClientRect(self.main, &mut r); } (r.right.max(1) as u32, r.bottom.max(1) as u32) }
    fn scale(&self, guide: bool) -> f32 {
        if !guide { let (w, h) = self.size(); return scale(w, h, self.ui.s.scale) }
        let r = screen(unsafe { MonitorFromWindow(self.guide, MONITOR_DEFAULTTONEAREST) });
        scale((r.right - r.left) as u32, (r.bottom - r.top) as u32, self.ui.s.scale)
    }

    fn paint(&mut self) -> windows::core::Result<()> {
        if !self.dirty && !self.ui.moving() { return Ok(()) }
        self.dirty = false;
        if let Err(e) = self.paint_once() {
            // the driver was updated or reset: once more with a new device, then it is a real error
            if self.gfx.alive() && e.code() != D2DERR_RECREATE_TARGET { return Err(e) }
            self.ui.drop_pictures();
            (self.surface, self.guide_surface) = (None, None);
            self.gfx = Gfx::new()?;
            self.dirty = true;
        }
        Ok(())
    }

    fn paint_once(&mut self) -> windows::core::Result<()> {
        if self.guide_open {
            let k = self.scale(true);
            let (w, h) = guide_size(k);
            if self.guide_surface.is_none() { self.guide_surface = Some(Surface::window(&self.gfx, self.guide, w, h)?) }
            let s = self.guide_surface.as_mut().unwrap();
            s.resize(w, h)?;
            s.frame(&self.gfx, k, |c| self.ui.draw_guide(c))?;
            if !self.gaming || self.asleep { return Ok(()) }
            // two windows, one state: what still moves in either keeps the frames coming
            let moving = self.ui.moving();
            self.paint_main()?;
            if moving { self.dirty = true }
            return Ok(());
        }
        self.paint_main()
    }

    fn paint_main(&mut self) -> windows::core::Result<()> {
        let ((w, h), k) = (self.size(), self.scale(false));
        if self.surface.is_none() { self.surface = Some(Surface::window(&self.gfx, self.main, w, h)?) }
        let s = self.surface.as_mut().unwrap();
        s.resize(w, h)?;
        s.frame(&self.gfx, k, |c| self.ui.draw(c, w as f32 / k, h as f32 / k))
    }

    // ---------- modes ----------

    fn command(&mut self, c: usize) {
        match c {
            0 => self.show(),
            1 => self.hide(),
            2 => if self.gaming && self.front { self.hide() } else { self.show() },
            3 => self.toggle_guide(),
            _ => self.quit = true,
        }
    }

    /// Gaming mode. Never over a running game: whoever asks is not the person playing it.
    fn show(&mut self) {
        if !system::game_in_front() { self.appear() }
    }

    fn appear(&mut self) {
        self.close_guide(false);
        if !self.gaming || self.asleep { self.fit() }
        self.gaming = true;
        self.status();
        self.asleep = false;
        self.ui.gaming = true;
        self.dirty = true;
        // drawn before it is shown: no empty window flashes
        let _ = self.paint();
        unsafe { let _ = ShowWindow(self.main, SW_SHOW); }
        fg::force(self.main.0.cast());
    }

    /// The traditional desktop is still there as it was left; this window only gets out of its way.
    fn hide(&mut self) {
        self.close_guide(false);
        self.ui.close_power();
        self.stop_speed();
        if self.rest.rests() {
            // this window stays until there is something to see below it
            self.ui.say("Opening the desktop…");
            let _ = self.paint();
            self.rest.wake();
            rest::wait_for_desktop(Duration::from_secs(8));
            self.ui.note = None;
        }
        unsafe { let _ = ShowWindow(self.main, SW_HIDE); }
        (self.gaming, self.front, self.ui.gaming) = (false, false, false);
        self.release();
        self.save();
    }

    fn fit(&mut self) {
        let r = screen(unsafe { MonitorFromWindow(self.main, MONITOR_DEFAULTTOPRIMARY) });
        unsafe { let _ = SetWindowPos(self.main, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
        self.ui.drop_pictures(); // each picture was made for the old size
        self.dirty = true;
    }

    // ---------- the guide ----------

    fn toggle_guide(&mut self) {
        if self.guide_open { return self.close_guide(true) }
        let game = system::game_in_front();
        if game && !self.ui.s.guide_over_games { return }
        self.before = unsafe { GetForegroundWindow() }.0 as isize;
        (self.guide_open, self.ui.guide_open, self.dirty) = (true, true, true);
        self.ui.guide = Default::default();
        self.hear(false);
        self.ui.clock = system::clock();
        self.pad.reset();
        self.place_guide();
        let _ = self.paint();
        unsafe { let _ = ShowWindow(self.guide, SW_SHOWNOACTIVATE); }
        // a game keeps the focus: the guide only lies over it. So does our own window, which passes its keys on; losing the
        // focus would also bring the other desktop's taskbar up over it.
        if !game && !self.front { fg::force(self.guide.0.cast()) }
    }

    /// At the left edge of the screen that is being used.
    fn place_guide(&mut self) {
        unsafe {
            let r = screen(MonitorFromWindow(HWND(self.before as _), MONITOR_DEFAULTTOPRIMARY));
            let k = scale((r.right - r.left) as u32, (r.bottom - r.top) as u32, self.ui.s.scale);
            let (w, h) = guide_size(k);
            let _ = SetWindowPos(self.guide, Some(HWND_TOPMOST), r.left + (24.0 * k) as i32, r.top + (r.bottom - r.top - h as i32) / 2, w as i32, h as i32, SWP_NOACTIVATE);
        }
        self.dirty = true;
    }

    fn close_guide(&mut self, back: bool) {
        if !self.guide_open { return }
        (self.guide_open, self.ui.guide_open) = (false, false);
        let ours = unsafe { GetForegroundWindow() } == self.guide;
        unsafe { let _ = ShowWindow(self.guide, SW_HIDE); }
        self.guide_surface = None;
        if back && ours && self.before != 0 { fg::force(self.before as _) }
        if !self.gaming { self.release() }
        self.pad.reset();
    }

    // ---------- work ----------

    fn carry_out(&mut self, effects: Vec<Effect>) {
        for e in effects {
            match e {
                Effect::Launch { id, name, what } => self.launch(id, name, what),
                Effect::Desktop => { self.hide(); if self.ui.replaces { std::thread::spawn(shell::give_desktop); } }
                Effect::Replace(on) => {
                    let ok = shell::replace(on);
                    self.ui.replaces = shell::replaces();
                    self.ui.say(if !ok { "Windows did not accept the change." } else if on { "Gaming Desktop replaces the desktop from the next sign-in." } else { "The normal desktop is back from the next sign-in." });
                }
                Effect::Gaming => self.show(),
                Effect::CloseGuide => self.close_guide(true),
                Effect::Folder(d) => if !system::open_folder(&d) { self.ui.say("The folder could not be opened.") },
                Effect::Pick { game } => self.pick(game),
                Effect::Scan => self.scan(),
                Effect::Save => self.save(),
                Effect::Hotkey => self.hotkey(),
                Effect::Window(h) => system::show_window(h),
                Effect::Level { mic, to } => { system::set_volume(mic, to); self.hear(mic) }
                Effect::Mute { mic } => { system::toggle_mute(mic); self.hear(mic) }
                Effect::Device(id) => { if !system::use_device(&id) { self.ui.say("Windows could not switch to that device.") } self.status() }
                Effect::LookForUpdates => self.update(|_, tell| tell(updates::look())),
                Effect::InstallUpdates(ids) => { self.cancel.store(false, Relaxed); self.update(move |cancel, tell| updates::install(&ids, cancel, tell)) }
                Effect::CancelUpdates => self.cancel.store(true, Relaxed),
                Effect::Restart => { self.save(); if !updates::restart() { self.ui.say("Windows could not restart.") } }
                Effect::TurnOff => { self.save(); if !system::turn_off() { self.ui.say("Windows could not turn off the PC.") } }
                Effect::Lock => if !system::lock() { self.ui.say("Windows could not lock the PC.") },
                Effect::Speed(true) => {
                    let send = self.send.clone();
                    self.stop_speed = Arc::default();
                    let stop = self.stop_speed.clone();
                    std::thread::spawn(move || speed::run(&stop, &|m| { let _ = send.send(Result_::Speed(m)); wake(); }));
                }
                Effect::Boost(true) => {
                    let send = self.send.clone();
                    self.stop_boost = Arc::default();
                    let (stop, groups) = (self.stop_boost.clone(), self.ui.chosen_services());
                    std::thread::spawn(move || boost::run(&groups, &stop, &|m| { let _ = send.send(Result_::Boost(m)); wake(); }));
                }
                Effect::LookForChoices => self.look_for_choices(),
                Effect::Boost(false) => self.stop_boost.store(true, Relaxed),
                Effect::Speed(false) => self.stop_speed(),
                Effect::HomeButton => self.watch_home(),
            }
        }
    }

    /// Runs a part of Windows Update beside the window; what it tells comes back through `finished`.
    fn update(&mut self, job: impl FnOnce(&AtomicBool, &dyn Fn(updates::Msg)) + Send + 'static) {
        let (send, cancel) = (self.send.clone(), self.cancel.clone());
        std::thread::spawn(move || job(&cancel, &|m| { let _ = send.send(Result_::Update(m)); wake(); }));
    }

    /// Asks each launcher's shop for what was typed; the answers come back through `finished`, the quicker one first.
    fn shop(&mut self) {
        if let Some(q) = self.ui.city_due() {
            let send = self.send.clone();
            std::thread::spawn(move || { let found = weather::find(&q); let _ = send.send(Result_::Cities(q, found)); wake(); });
        }
        let Some((query, launchers)) = self.ui.shop_for(stores::launchers) else { return };
        self.dirty = true;
        for p in launchers {
            let (send, query) = (self.send.clone(), query.clone());
            std::thread::spawn(move || { let _ = send.send(Result_::Offers(stores::search(p, &query))); wake(); });
        }
    }

    fn look_for_choices(&self) {
        let send = self.send.clone();
        std::thread::spawn(move || { let _ = send.send(Result_::Choices(Choices { apps: closer::running(), services: boost::running() })); wake(); });
    }

    /// Gaming Mode has its permission: now the picked apps go.
    fn close_apps(&self) {
        let (send, picked) = (self.send.clone(), self.ui.s.close_apps.clone());
        if !picked.is_empty() { std::thread::spawn(move || { let _ = send.send(Result_::Closed(closer::close(&picked))); wake(); }); }
    }

    /// Nobody is looking any more, or a game wants the connection.
    fn stop_speed(&self) { self.stop_speed.store(true, Relaxed) }

    fn launch(&mut self, id: Option<String>, name: String, what: Launch) {
        self.stop_speed();
        self.close_guide(false);
        if let Some(id) = id {
            let t = now();
            if let Some(i) = self.ui.games.iter().position(|g| g.id == id) { let mut g = self.ui.games.remove(i); g.last_played = t; self.ui.games.insert(0, g) }
            self.ui.s.launched.insert(id, t);
            self.save();
        }
        self.ui.say(format!("Starting {name}…"));
        let send = self.send.clone();
        // a cold client or a Store app takes seconds to answer
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let _ = send.send(Result_::Started { name, ok: system::start(&what) });
            wake();
        });
    }

    fn scan(&mut self) {
        if self.ui.scanning { return }
        self.ui.scanning = true;
        self.dirty = true;
        let (s, send) = (self.ui.s.clone(), self.send.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let games = library::scan(&s);
            let _ = send.send(Result_::Found(Found { games, apps: apps(&s), pins: system::pins() }));
            wake();
        });
    }

    fn finished(&mut self, r: Result_) {
        self.dirty = true;
        match r {
            Result_::Started { ok: true, .. } => {}
            Result_::Started { name, ok: false } => self.ui.say(format!("{name} did not start. Is its launcher still installed?")),
            Result_::Update(m) => { let e = self.ui.updates.heard(m); self.carry_out(e) }
            Result_::Perf(s) => self.ui.heard(s),
            Result_::Offers(a) => self.ui.offered(a),
            Result_::Weather(p, n) => self.ui.weather_came(&p, n),
            Result_::Cities(q, found) => self.ui.city_found(&q, found),
            Result_::Choices(c) => self.ui.found_choices(c),
            Result_::Closed(r) => { if let Some(t) = r.text() { self.ui.say(t) } self.look_for_choices() }
            Result_::Boost(m) => {
                match &m { boost::Msg::Working => self.close_apps(), boost::Msg::Off(Some(why)) => self.ui.say(format!("Gaming Mode is off. {why}.")), _ => {} }
                self.ui.boost.heard(m);
            }
            Result_::Speed(m) => self.ui.speed.heard(m),
            Result_::Status(s) => (self.ui.sound, self.ui.net) = (s.sound, s.net),
            Result_::Found(f) => {
                if self.ui.scanned { let n = f.games.iter().filter(|g| g.installed).count(); self.ui.say(format!("{n} installed game{} found", if n == 1 { "" } else { "s" })) }
                (self.ui.games, self.ui.apps, self.ui.pins, self.ui.scanning, self.ui.scanned) = (f.games, f.apps, f.pins, false, true);
                self.ui.drives = system::drives();
            }
        }
    }

    fn save(&mut self) { if let Err(e) = self.ui.s.save(&settings::file()) { self.ui.say(format!("The settings could not be saved: {e}")) } }

    fn hotkey(&mut self) {
        let (name, mods, key) = HOTKEYS[self.ui.s.hotkey];
        unsafe {
            let _ = UnregisterHotKey(Some(self.main), 1);
            if key != 0 && RegisterHotKey(Some(self.main), 1, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, key).is_err() { self.ui.say(format!("{name} is used by another program. Choose another shortcut in Settings.")) }
        }
    }

    fn watch_home(&mut self) {
        self.home = None;
        if self.ui.s.guide_button { self.home = Home::watch(self.main, HOME); self.ui.home_button = self.home.is_some() }
    }

    fn pick(&mut self, game: bool) {
        let choose = || -> windows::core::Result<String> {
            unsafe {
                let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                d.SetTitle(if game { w!("Choose a game") } else { w!("Choose an app") })?;
                d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Programs and shortcuts"), pszSpec: w!("*.exe;*.lnk;*.url") }])?;
                d.SetOptions(d.GetOptions()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | windows::Win32::UI::Shell::FOS_NODEREFERENCELINKS)?;
                d.Show(Some(self.main))?;
                let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0.cast()));
                Ok(s)
            }
        };
        let Ok(path) = choose() else { return }; // cancelled
        if self.ui.s.manual.iter().any(|m| m.game == game && m.path.eq_ignore_ascii_case(&path)) { return self.ui.say("It is already there.") }
        let m = Manual { name: std::path::Path::new(&path).file_stem().map_or(path.clone(), |s| s.to_string_lossy().into_owned()), path, game };
        self.ui.say(format!("{} was added", m.name));
        if game { self.ui.games.push(library::manual(&m)); self.ui.page = Page::Library } else { self.ui.apps.insert(0, AppRow { name: m.name.clone(), row: m.path.clone(), manual: true }) }
        self.ui.s.manual.push(m);
        self.save();
        self.dirty = true;
    }
}
