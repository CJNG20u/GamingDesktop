//! A second, administrator copy of this program behind Windows' own permission prompt, and the pipe to it. The window itself
//! never runs as administrator.
use std::{fs::File, os::windows::{fs::OpenOptionsExt, io::FromRawHandle}, path::Path, time::Duration};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
        System::{Pipes::*, SystemInformation::GetTickCount64, Threading::WaitForSingleObject},
        UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
    },
    core::{HSTRING, PCWSTR, Result, w},
};

const PIPE: &str = r"\\.\pipe\GamingDesktop-";

/// Starts `exe <flag> <tag> <rest>` and waits until it is on the pipe. None = it ended without coming.
pub fn start(exe: &Path, flag: &str, rest: &str) -> Result<Option<File>> {
    unsafe {
        let tag = format!("{}-{:x}", std::process::id(), GetTickCount64());
        // PIPE_NOWAIT only until the other side is there: it may also end without ever connecting
        let pipe = CreateNamedPipeW(&HSTRING::from(format!("{PIPE}{tag}")), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, None);
        if pipe.is_invalid() { return Err(windows::core::Error::from_thread()) }
        let file = File::from_raw_handle(pipe.0);
        let exe = HSTRING::from(exe);
        let args = HSTRING::from(format!("{flag} {tag} {rest}"));
        let mut run = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
        ShellExecuteExW(&mut run)?;
        let there = loop {
            match ConnectNamedPipe(pipe, None) { Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => break true, _ => {} }
            if WaitForSingleObject(run.hProcess, 0) == WAIT_OBJECT_0 { break false }
            std::thread::sleep(Duration::from_millis(50));
        };
        let _ = CloseHandle(run.hProcess);
        if !there { return Ok(None) }
        SetNamedPipeHandleState(pipe, Some(&PIPE_WAIT), None, None)?;
        Ok(Some(file))
    }
}

pub fn is_tag(tag: &str) -> bool { !tag.is_empty() && tag.chars().all(|c| c.is_ascii_hexdigit() || c == '-') }

/// The administrator's end of the pipe.
pub fn open(tag: &str) -> Option<File> {
    // whoever holds the other end may know who we are, but not act with our rights
    const SECURITY_IDENTIFICATION: u32 = 0x1_0000;
    File::options().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(format!("{PIPE}{tag}")).ok()
}
