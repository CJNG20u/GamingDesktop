//! The Windows key while our window is in front: pressed by itself it is for our taskbar, not for a Start menu over it. Windows and
//! docks such as Pixel Perch take the key with a keyboard hook or a hot key, so it has to be taken before them, with a hook as well.
//! The newest hook is asked first: ours is made anew each time our window comes to the front, and every few seconds while it stays there,
//! as a dock that starts with Windows comes after us. Behind another window there is none.
//! Win with another key (Win+D, Win+L) stays what it is.
use super::*;
use std::{cell::Cell, thread::JoinHandle};
use windows::Win32::System::Threading::GetCurrentThreadId;

/// Marks the keys we send, which the hook leaves alone. Those of others count: a PC played from afar gets all its keys sent.
const OURS: usize = 0x4744;
/// Means nothing to Windows. Between Win's down and up it keeps Start closed.
const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);
/// How often it becomes the newest again, in milliseconds.
const RENEW: u32 = 3000;

#[derive(Clone, Copy, Default)]
struct Alone(bool);
impl Alone {
    /// A key goes down or up. `first`: it was not down already, and nothing else is held. True when Win was pressed by itself.
    fn key(&mut self, win: bool, up: bool, first: bool) -> bool {
        match (win, up) {
            (true, true) => std::mem::take(&mut self.0),
            // held, it repeats
            (true, false) => { if first { self.0 = true } false }
            (false, false) => { self.0 = false; false }
            (false, true) => false,
        }
    }
}
thread_local! { static ALONE: Cell<Alone> = const { Cell::new(Alone(false)) }; }

pub(super) struct WinKey { id: u32, thread: Option<JoinHandle<()>> }
impl WinKey {
    /// On a thread of its own: every key of the PC waits for a hook, and drawing must not hold it up.
    pub(super) fn new() -> Option<WinKey> {
        let (send, ready) = mpsc::channel();
        let thread = std::thread::Builder::new().name("win-key".into()).spawn(move || unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE); // the queue `drop` writes to
            let make = || GetModuleHandleW(None).and_then(|m| SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), Some(m.into()), 0));
            let first = make();
            let _ = send.send(first.is_ok().then(|| GetCurrentThreadId()));
            let Ok(mut now) = first else { return };
            SetTimer(None, 0, RENEW, None);
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                // no key gets between the two: this thread answers for both
                if msg.message == WM_TIMER && let Ok(new) = make() { let _ = UnhookWindowsHookEx(std::mem::replace(&mut now, new)); }
            }
            let _ = UnhookWindowsHookEx(now);
        }).ok()?;
        Some(WinKey { id: ready.recv().ok()??, thread: Some(thread) })
    }
}
impl Drop for WinKey {
    fn drop(&mut self) {
        unsafe { let _ = PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)); }
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }

/// Win goes up for everybody else, in a way that opens nothing.
fn let_go(win: u32) {
    let key = |k: VIRTUAL_KEY, f: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: f, dwExtraInfo: OURS, ..Default::default() } } };
    let keys = [key(NOTHING, KEYBD_EVENT_FLAGS(0)), key(NOTHING, KEYEVENTF_KEYUP), key(VIRTUAL_KEY(win as u16), KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)];
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32); }
}

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with HC_ACTION lParam points to the key
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if k.dwExtraInfo != OURS {
            let win = [VK_LWIN, VK_RWIN].iter().any(|w| w.0 as u32 == k.vkCode);
            let up = k.flags.contains(LLKHF_UP);
            let main = MAIN.get().map(|h| HWND(*h as _));
            let first = win && !up && !held(VIRTUAL_KEY(k.vkCode as u16)) && ![VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().any(held) && Some(unsafe { GetForegroundWindow() }) == main;
            let mut a = ALONE.get();
            let ours = a.key(win, up, first);
            ALONE.set(a);
            if ours {
                let_go(k.vkCode);
                let _ = unsafe { PostMessageW(main, WIN_KEY, WPARAM(0), LPARAM(0)) };
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::Alone;
    const DOWN: bool = false;
    const UP: bool = true;

    #[test]
    fn only_the_windows_key_by_itself_is_taken() {
        let mut a = Alone::default();
        assert!(!a.key(true, DOWN, true));
        assert!(!a.key(true, DOWN, false), "it repeats while it is held");
        assert!(a.key(true, UP, false));
        assert!(!a.key(true, UP, false), "once");
        // Win+D
        a.key(true, DOWN, true);
        a.key(false, DOWN, false);
        a.key(false, UP, false);
        assert!(!a.key(true, UP, false));
        // a key from before is let go in between
        a.key(true, DOWN, true);
        a.key(false, UP, false);
        assert!(a.key(true, UP, false));
        // with Ctrl held, or behind another window
        a.key(true, DOWN, false);
        assert!(!a.key(true, UP, false));
    }
}
