//! Windows Update through the documented Windows Update Agent interface. Looking needs no rights. Downloading and installing
//! do: a second copy of this program does that behind Windows' own permission prompt and reports over a pipe, so the window
//! itself never runs as administrator. Nothing here restarts the PC by itself.
use serde_json::{Value, json};
use std::{fs::File, io::{BufRead, BufReader, Read, Write}, os::windows::{fs::OpenOptionsExt, io::FromRawHandle}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::Duration};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
        System::{Com::*, Pipes::*, Threading::WaitForSingleObject, UpdateAgent::*, Variant::VARIANT},
        UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
    },
    core::{BSTR, HSTRING, Interface, PCWSTR, Ref, implement, w},
};

pub const HELPER: &str = "--install-updates";
const PIPE: &str = r"\\.\pipe\GamingDesktop-updates-";

/// `optional`: Windows would not install it by itself (drivers, previews). `terms`: it has a licence nobody accepted yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found { pub id: String, pub title: String, pub size: u64, pub optional: bool, pub terms: bool }

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Found(Vec<Found>, bool),
    Download { n: usize, of: usize, percent: u32 },
    Install { n: usize, of: usize, percent: u32 },
    Done { installed: Vec<String>, failed: usize, restart: bool },
    Failed(String),
    Cancelled,
}

type R<T> = windows::core::Result<T>;

fn session() -> R<IUpdateSession> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)
    }
}

/// The same search WinRust's Settings makes: drivers too, as Windows Update itself offers them.
fn search(s: &IUpdateSession) -> R<IUpdateCollection> { unsafe { s.CreateUpdateSearcher()?.Search(&BSTR::from("IsInstalled=0 and IsHidden=0"))?.Updates() } }

fn describe(u: &IUpdate) -> R<Found> {
    unsafe {
        let browse = u.cast::<IUpdate3>().and_then(|u| u.BrowseOnly()).is_ok_and(|b| b.as_bool());
        let d = u.MaxDownloadSize().unwrap_or_default();
        Ok(Found {
            id: u.Identity()?.UpdateID()?.to_string(), title: u.Title()?.to_string(), size: d.Anonymous2.Lo64,
            optional: browse || !u.AutoSelectOnWebSites()?.as_bool(), terms: !u.EulaAccepted()?.as_bool(),
        })
    }
}

pub fn restart_needed() -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance::<_, ISystemInformation>(&SystemInformation, None, CLSCTX_INPROC_SERVER).and_then(|s| s.RebootRequired()).is_ok_and(|b| b.as_bool())
    }
}

/// Takes seconds to minutes: call it on a thread.
pub fn look() -> Msg {
    let found = || -> R<Vec<Found>> { unsafe { let c = search(&session()?)?; (0..c.Count()?).map(|i| describe(&c.get_Item(i)?)).collect() } };
    match found() { Ok(f) => Msg::Found(f, restart_needed()), Err(e) => Msg::Failed(explain(e.code().0 as u32, &e.message())) }
}

fn explain(code: u32, text: &str) -> String {
    match code {
        0x8007_0005 => "Windows refused: administrator rights are needed.".into(),
        0x8024_402c | 0x8024_401c | 0x8024_4022 | 0x8007_2ee2 | 0x8007_2ee7 | 0x8007_2efd => "Windows Update could not be reached. Check the internet connection.".into(),
        0x8024_0016 => "Windows is already installing something. Try again when it is done.".into(),
        0x8007_0422 => "The Windows Update service is turned off on this PC.".into(),
        _ => format!("Windows Update reported an error: {} (0x{code:08X})", text.trim()).replace(":  (", " ("),
    }
}

// ---------- the lines on the pipe ----------

fn write(m: &Msg) -> String {
    let step = |s: &str, n: &usize, of: &usize, p: &u32| json!({"step": s, "n": n, "of": of, "percent": p});
    match m {
        Msg::Download { n, of, percent } => step("download", n, of, percent),
        Msg::Install { n, of, percent } => step("install", n, of, percent),
        Msg::Done { installed, failed, restart } => json!({"step": "done", "installed": installed, "failed": failed, "restart": restart}),
        Msg::Failed(t) => json!({"step": "failed", "text": t}),
        Msg::Found(..) | Msg::Cancelled => json!({"step": "cancelled"}),
    }.to_string() + "\n"
}

fn read(line: &str) -> Option<Msg> {
    let v: Value = serde_json::from_str(line).ok()?;
    let num = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
    let (n, of, percent) = (num("n"), num("of"), num("percent").min(100) as u32);
    Some(match v["step"].as_str()? {
        "download" => Msg::Download { n, of, percent },
        "install" => Msg::Install { n, of, percent },
        "done" => Msg::Done { installed: v["installed"].as_array()?.iter().filter_map(|x| Some(x.as_str()?.to_string())).collect(), failed: num("failed"), restart: v["restart"].as_bool()? },
        "failed" => Msg::Failed(v["text"].as_str()?.into()),
        "cancelled" => Msg::Cancelled,
        _ => return None,
    })
}

/// An update's id is a GUID. Nothing else gets onto the administrator's command line or is taken from it.
fn is_id(s: &str) -> bool { s.len() == 36 && s.chars().enumerate().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() }) }

// ---------- the window's side ----------

/// Asks for permission, then follows the installing copy until it ends. Runs on a thread.
pub fn install(ids: &[String], cancel: &AtomicBool, tell: impl Fn(Msg)) {
    let ids: Vec<&str> = ids.iter().map(String::as_str).filter(|i| is_id(i)).collect();
    if ids.is_empty() { return tell(Msg::Failed("Nothing was chosen to install.".into())) }
    match unsafe { follow(&std::env::current_exe().unwrap_or_default(), &ids, cancel, &tell) } {
        Ok(last) => tell(last),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => tell(Msg::Cancelled), // "No" at the prompt
        Err(e) => tell(Msg::Failed(explain(e.code().0 as u32, &e.message()))),
    }
}

unsafe fn follow(exe: &std::path::Path, ids: &[&str], cancel: &AtomicBool, tell: &impl Fn(Msg)) -> R<Msg> {
    unsafe {
        let tag = format!("{}-{:x}", std::process::id(), windows::Win32::System::SystemInformation::GetTickCount64());
        // PIPE_NOWAIT only until the other side is there: it may also end without ever connecting
        let pipe = CreateNamedPipeW(&HSTRING::from(format!("{PIPE}{tag}")), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, None);
        if pipe.is_invalid() { return Err(windows::core::Error::from_thread()) }
        let file = File::from_raw_handle(pipe.0);
        let exe = HSTRING::from(exe);
        let args = HSTRING::from(format!("{HELPER} {tag} {}", ids.join(" ")));
        let mut run = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
        ShellExecuteExW(&mut run)?;
        let ended = || WaitForSingleObject(run.hProcess, 0) == WAIT_OBJECT_0;
        let gone = || Msg::Failed("The installation ended unexpectedly. Check for updates again to see what is left.".into());
        loop {
            match ConnectNamedPipe(pipe, None) { Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => break, _ => {} }
            if ended() { let _ = CloseHandle(run.hProcess); return Ok(gone()) }
            std::thread::sleep(Duration::from_millis(50));
        }
        SetNamedPipeHandleState(pipe, Some(&PIPE_WAIT), None, None)?;
        let _ = CloseHandle(run.hProcess);
        let mut asked = false;
        for line in BufReader::new(&file).lines().map_while(Result::ok) {
            let Some(m) = read(&line) else { continue };
            match m {
                // closing the pipe stops a download; once Windows installs, it must be left to finish
                Msg::Download { .. } if cancel.load(Relaxed) => return Ok(Msg::Cancelled),
                Msg::Install { .. } if !asked => {
                    if cancel.load(Relaxed) { return Ok(Msg::Cancelled) }
                    asked = true;
                    let _ = (&file).write_all(b"y");
                    tell(m);
                }
                Msg::Download { .. } | Msg::Install { .. } => tell(m),
                last => return Ok(last),
            }
        }
        Ok(gone())
    }
}

// ---------- the administrator's side ----------

#[implement(IDownloadProgressChangedCallback, IDownloadCompletedCallback, IInstallationProgressChangedCallback, IInstallationCompletedCallback)]
struct Quiet; // Windows insists on being given listeners; asking the job now and then is simpler
impl IDownloadProgressChangedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IDownloadJob>, _: Ref<IDownloadProgressChangedCallbackArgs>) -> R<()> { Ok(()) } }
impl IDownloadCompletedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IDownloadJob>, _: Ref<IDownloadCompletedCallbackArgs>) -> R<()> { Ok(()) } }
impl IInstallationProgressChangedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IInstallationJob>, _: Ref<IInstallationProgressChangedCallbackArgs>) -> R<()> { Ok(()) } }
impl IInstallationCompletedCallback_Impl for Quiet_Impl { fn Invoke(&self, _: Ref<IInstallationJob>, _: Ref<IInstallationCompletedCallbackArgs>) -> R<()> { Ok(()) } }

/// `--install-updates <pipe> <id>...`, started by `install`.
pub fn helper(args: &[String]) -> i32 {
    let [tag, ids @ ..] = args else { return 2 };
    if ids.is_empty() || !ids.iter().all(|i| is_id(i)) || !tag.chars().all(|c| c.is_ascii_hexdigit() || c == '-') { return 2 }
    // whoever holds the other end may know who we are, but not act with our rights
    const SECURITY_IDENTIFICATION: u32 = 0x1_0000;
    let Ok(mut pipe) = File::options().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(format!("{PIPE}{tag}")) else { return 1 };
    let end = unsafe { work(ids, &mut pipe) }.unwrap_or_else(|e| Msg::Failed(explain(e.code().0 as u32, &e.message())));
    let _ = pipe.write_all(write(&end).as_bytes());
    0
}

unsafe fn work(ids: &[String], pipe: &mut File) -> R<Msg> {
    let step = Duration::from_millis(400);
    unsafe {
        let mut say = |m: Msg| pipe.write_all(write(&m).as_bytes()).is_ok();
        say(Msg::Download { n: 0, of: ids.len(), percent: 0 });
        let s = session()?;
        let all = search(&s)?;
        let chosen: IUpdateCollection = CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER)?;
        let mut names = vec![];
        for i in 0..all.Count()? {
            let u = all.get_Item(i)?;
            let f = describe(&u)?;
            if ids.contains(&f.id) && !f.terms { chosen.Add(&u)?; names.push(f.id) }
        }
        let of = names.len();
        if of == 0 { return Ok(Msg::Failed("Windows no longer offers these updates. Check again.".into())) }

        let d = s.CreateUpdateDownloader()?;
        d.SetUpdates(&chosen)?;
        let (a, b): (IDownloadProgressChangedCallback, IDownloadCompletedCallback) = (Quiet.into(), Quiet.into());
        let job = d.BeginDownload(&a, &b, &VARIANT::default())?;
        while !job.IsCompleted()?.as_bool() {
            let (n, percent) = job.GetProgress().map_or((0, 0), |p| (p.CurrentUpdateIndex().unwrap_or(0), p.PercentComplete().unwrap_or(0)));
            if !say(Msg::Download { n: n as usize + 1, of, percent: percent.max(0) as u32 }) { job.RequestAbort()?; let _ = d.EndDownload(&job); return Ok(Msg::Cancelled) }
            std::thread::sleep(step);
        }
        d.EndDownload(&job)?;

        let i = s.CreateUpdateInstaller()?;
        if i.cast::<IUpdateInstaller>()?.RebootRequiredBeforeInstallation()?.as_bool() { return Ok(Msg::Failed("Windows has to restart before it can install more. Restart the PC and try again.".into())) }
        if let Ok(q) = i.cast::<IUpdateInstaller2>() { let _ = q.SetForceQuiet(true.into()); }
        i.SetUpdates(&chosen)?;
        // the window agrees once more, so that "Cancel" and the start of the installation cannot cross each other
        if !say(Msg::Install { n: 1, of, percent: 0 }) || pipe.read_exact(&mut [0u8]).is_err() { return Ok(Msg::Cancelled) }
        let (a, b): (IInstallationProgressChangedCallback, IInstallationCompletedCallback) = (Quiet.into(), Quiet.into());
        let job = i.BeginInstall(&a, &b, &VARIANT::default())?;
        while !job.IsCompleted()?.as_bool() {
            let (n, percent) = job.GetProgress().map_or((0, 0), |p| (p.CurrentUpdateIndex().unwrap_or(0), p.PercentComplete().unwrap_or(0)));
            let _ = pipe.write_all(write(&Msg::Install { n: n as usize + 1, of, percent: percent.max(0) as u32 }).as_bytes()); // finishes also when the window is gone
            std::thread::sleep(step);
        }
        let r = i.EndInstall(&job)?;
        let ok = |k: usize| r.GetUpdateResult(k as i32).and_then(|u| u.ResultCode()).is_ok_and(|c| c == orcSucceeded || c == orcSucceededWithErrors);
        let installed: Vec<String> = names.iter().enumerate().filter(|(k, _)| ok(*k)).map(|(_, n)| n.clone()).collect();
        Ok(Msg::Done { failed: of - installed.len(), installed, restart: r.RebootRequired()?.as_bool() || restart_needed() })
    }
}

/// Only ever after a person confirmed it. Without force: a program with unsaved work can still hold it up.
pub fn restart() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(winrust_common::launch::system_program("shutdown.exe")).args(["/r", "/t", "0"]).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        for m in [Msg::Download { n: 1, of: 3, percent: 40 }, Msg::Install { n: 3, of: 3, percent: 100 }, Msg::Done { installed: vec!["a".into()], failed: 1, restart: true }, Msg::Failed("no \"net\"\n".into()), Msg::Cancelled] {
            let line = write(&m);
            assert_eq!(line.matches('\n').count(), 1);
            assert_eq!(read(&line), Some(m));
        }
        assert_eq!(read("{}"), None);
        assert_eq!(read("rubbish"), None);
    }

    /// Both halves over the real pipe, with an update that does not exist, so nothing can be installed. Shows a permission
    /// prompt unless run as administrator: GD_EXE=<gaming-desktop.exe> cargo test -p gaming-desktop -- --ignored the_two
    #[test]
    #[ignore]
    fn the_two_halves_talk_to_each_other() {
        let exe = std::path::PathBuf::from(std::env::var("GD_EXE").unwrap());
        let told = std::cell::RefCell::new(vec![]);
        let run = |cancel| unsafe { follow(&exe, &["00000000-0000-0000-0000-000000000000"], &AtomicBool::new(cancel), &|m| told.borrow_mut().push(m)) }.unwrap();
        assert_eq!(run(false), Msg::Failed("Windows no longer offers these updates. Check again.".into()));
        assert_eq!(told.borrow()[..], [Msg::Download { n: 0, of: 1, percent: 0 }]);
        assert_eq!(run(true), Msg::Cancelled);
    }

    #[test]
    fn only_update_ids_reach_the_administrator() {
        assert!(is_id("0f2a1c3d-1111-2222-3333-abcdefABCDEF"));
        assert!(!is_id("") && !is_id("0f2a1c3d-1111-2222-3333-abcdefABCDE\"") && !is_id("0f2a1c3d 1111 2222 3333 abcdefABCDEF"));
        assert_eq!(helper(&["1-a".into(), "x & calc".into()]), 2);
        assert_eq!(helper(&["..\\x".into(), "0f2a1c3d-1111-2222-3333-abcdefABCDEF".into()]), 2);
        assert_eq!(helper(&["1-a".into()]), 2);
    }
}
