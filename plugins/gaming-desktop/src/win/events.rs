//! What Windows tells the windows, left as `Event`s for the loop.
use super::*;

pub(super) enum Event { Command(usize), Wake, Home, WinKey, Key(u16), Char(char), Move(f32, f32, bool), Down(f32, f32, bool), Up(bool), Options(f32, f32, bool), Leave, Wheel(f32, bool), Active(bool, bool), Changed, Front, Quit, Screen, Shown }
thread_local! { pub(super) static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) }; }
pub(super) static MAIN: OnceLock<isize> = OnceLock::new();

fn push(e: Event) { EVENTS.with_borrow_mut(|q| q.push_back(e)) }
/// From any thread.
pub(super) fn wake() { if let Some(h) = MAIN.get() { let _ = unsafe { PostMessageW(Some(HWND(*h as _)), WAKE, WPARAM(0), LPARAM(0)) }; } }

pub(super) unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let guide = MAIN.get().is_some_and(|x| *x != h.0 as isize);
    let at = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    match m {
        COMMAND => push(Event::Command(wp.0)),
        WAKE => push(Event::Wake),
        HOME => push(Event::Home),
        WIN_KEY => push(Event::WinKey),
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
        WM_RBUTTONUP => push(Event::Options(at().0, at().1, guide)),
        WM_MOUSEWHEEL => push(Event::Wheel((wp.0 >> 16) as i16 as f32 / 120.0, wp.0 & 4 != 0)), // MK_SHIFT
        WM_MOUSEHWHEEL => push(Event::Wheel(-((wp.0 >> 16) as i16 as f32) / 120.0, true)),
        WM_XBUTTONUP => push(Event::Key(VK_BROWSER_BACK.0)),
        WM_ACTIVATE => { push(Event::Active(wp.0 & 0xffff != 0, guide)); return LRESULT(0) }
        WM_MOUSEACTIVATE if guide => return LRESULT(MA_NOACTIVATE as isize),
        WM_DEVICECHANGE => push(Event::Changed),
        WM_DISPLAYCHANGE | WM_DPICHANGED => push(Event::Screen),
        // also when another program does it: WinRust's taskbar shows a hidden window itself when its button is pressed
        WM_SHOWWINDOW if !guide && wp.0 != 0 => push(Event::Shown),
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
pub(super) unsafe extern "system" fn front(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { push(Event::Front) }
