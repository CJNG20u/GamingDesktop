//! Gaming Mode: background apps are slowed (`calmer.rs`), and services a game does not need stand still while it is on. They are only stopped, never disabled: how Windows
//! starts them stays as it was, so a restart always brings them back. An administrator's copy of this program stops them,
//! waits, and starts them again as soon as the window switches it off, is closed, or is gone.
use crate::{calmer, elevated};
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader, Write}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::ERROR_CANCELLED, System::Services::*}, core::{HSTRING, Result}};

pub const HELPER: &str = "--pause-services";

/// Everything that may be stopped, from Windows and from common makers: name, what is missed without it, services. The helper is
/// only told places in this list. Left out on purpose: protection, sound, network, input, Xbox and Steam, updates and downloads,
/// remote access, whatever may steer fans, what other programs need to start (Office), and SysMain, which also runs Windows'
/// memory compression.
pub const GROUPS: [(&str, &str, &[&str]); 17] = [
    ("Search index", "Windows search is slower and misses new files", &["WSearch"]),
    ("Printing", "You cannot print", &["Spooler"]),
    ("Fax", "You cannot send or receive faxes", &["Fax"]),
    ("Scanners and cameras", "You cannot scan or import pictures", &["StiSvc"]),
    ("iPhone over USB", "iTunes does not see an iPhone or iPad", &["Apple Mobile Device Service"]),
    ("Phone calls", "No calls through a linked phone", &["PhoneSvc"]),
    ("Windows AI", "Windows' AI features may not work", &["WSAIFabricSvc"]),
    ("Telemetry", "Usage data for Microsoft", &["DiagTrack"]),
    ("Error reports", "Crash reports for Microsoft", &["WerSvc"]),
    ("Health and experiences", "Windows' own upkeep suggestions", &["whesvc"]),
    ("Compatibility assistant", "Advice about old programs", &["PcaSvc"]),
    ("Link tracking", "Finds files again that shortcuts lost", &["TrkWks"]),
    ("Offline maps", "Map downloads", &["MapsBroker"]),
    ("Media sharing", "Media Player sharing at home", &["WMPNetworkSvc"]),
    ("Store demo", "Only used by PCs on show in shops", &["RetailDemo"]),
    ("Adobe helpers", "Adobe's updaters and licence checks", &["AdobeARMservice", "AdobeUpdateService", "AGSService"]),
    ("HP and Dell helpers", "The makers' telemetry and support tools", &["HPTouchpointAnalyticsService", "SupportAssistAgent"]),
];

/// The places in `GROUPS` of which something runs now.
pub fn running() -> Vec<usize> { (0..GROUPS.len()).filter(|i| GROUPS[*i].2.iter().any(|n| state(n) == Some(State::Running))).collect() }

/// The services at these places; None when one of them is not a place in the list.
fn chosen(places: &[String]) -> Option<Vec<&'static str>> { places.iter().map(|p| p.parse::<usize>().ok().and_then(|i| GROUPS.get(i))).collect::<Option<Vec<_>>>().map(|g| g.into_iter().flat_map(|g| g.2.iter().copied()).collect()) }

#[derive(Clone, Debug, PartialEq)]
pub enum Msg { /// Permission is given.
    Working, On { services: usize, apps: usize }, /// With a word about it when it did not go as asked.
    Off(Option<String>) }

// ---------- the window's side ----------

/// Runs on a thread for as long as Gaming Mode is on. `groups`: places in `GROUPS`. Always tells an `Off` last.
pub fn run(groups: &[usize], stop: &AtomicBool, tell: &dyn Fn(Msg)) {
    let running = running();
    let places: Vec<String> = groups.iter().filter(|g| running.contains(g)).map(usize::to_string).collect();
    if places.is_empty() { return without_services(stop, tell) }
    let pipe = match elevated::start(&std::env::current_exe().unwrap_or_default(), HELPER, &places.join(" ")) {
        Ok(Some(p)) => p,
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return tell(Msg::Off(Some("Permission was not given".into()))),
        _ => return tell(Msg::Off(Some("It could not be started".into()))),
    };
    tell(Msg::Working);
    calmer::begin();
    let (mut paused, mut watch, mut told) = (None, calmer::Watch::new(), None);
    // a line comes twice a second
    for line in BufReader::new(&pipe).lines().map_while(std::result::Result::ok) {
        if paused.is_none() { paused = read(&line) }
        if stop.load(Relaxed) { break }
        let apps = watch.look();
        if let Some(p) = &paused && told != Some(apps) { told = Some(apps); tell(Msg::On { services: p.len(), apps }) }
    }
    drop(pipe); // the helper hears this and starts them again
    calmer::end();
    let left = missing(&paused.unwrap_or_default(), Duration::from_secs(25), state);
    let note = match left { 0 if stop.load(Relaxed) => None, 0 => Some("It ended by itself".into()), n => Some(format!("{n} not started again: restart the PC")) };
    tell(Msg::Off(note));
}

/// Nothing to pause: Windows has no permission to ask for.
fn without_services(stop: &AtomicBool, tell: &dyn Fn(Msg)) {
    tell(Msg::Working);
    calmer::begin();
    let (mut watch, mut told) = (calmer::Watch::new(), None);
    while !stop.load(Relaxed) {
        let apps = watch.look();
        if told != Some(apps) { told = Some(apps); tell(Msg::On { services: 0, apps }) }
        std::thread::sleep(Duration::from_millis(500));
    }
    calmer::end();
    tell(Msg::Off(None));
}

fn read(line: &str) -> Option<Vec<String>> { serde_json::from_str::<Value>(line).ok()?["paused"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_string)).collect()) }

/// How many still stand after `time`. One that cannot be asked does not count.
fn missing(names: &[String], time: Duration, state: impl Fn(&str) -> Option<State>) -> usize {
    let end = Instant::now() + time;
    loop {
        let n = names.iter().filter(|n| matches!(state(n), Some(State::Stopped | State::Changing))).count();
        if n == 0 || Instant::now() >= end { return n }
        std::thread::sleep(Duration::from_millis(300));
    }
}

// ---------- the administrator's side ----------

/// `--pause-services <pipe> <place>...`, started by `run`.
pub fn helper(args: &[String]) -> i32 {
    let [tag, places @ ..] = args else { return 2 };
    let Some(services) = chosen(places).filter(|s| !s.is_empty() && elevated::is_tag(tag)) else { return 2 };
    let Some(mut pipe) = elevated::open(tag) else { return 1 };
    let paused: Vec<&str> = services.into_iter().filter(|n| state(n) == Some(State::Running) && ask_to_stop(n)).collect();
    // they stop side by side
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end && paused.iter().any(|n| state(n) != Some(State::Stopped)) { std::thread::sleep(Duration::from_millis(100)) }
    let mut line = json!({"paused": paused}).to_string() + "\n";
    while pipe.write_all(line.as_bytes()).is_ok() {
        line = "\n".into();
        std::thread::sleep(Duration::from_millis(500));
    }
    let end = Instant::now() + Duration::from_secs(20);
    for n in paused { bring_back(n, end, state, |n| { let _ = service(n, SERVICE_START, |s| unsafe { StartServiceW(s, None) }); }) }
    0
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State { Running, Stopped, /// On its way to one of the two.
    Changing }

/// Until it runs again; one that is still stopping has to finish that first.
fn bring_back(name: &str, end: Instant, state: impl Fn(&str) -> Option<State>, start: impl Fn(&str)) {
    loop {
        match state(name) { Some(State::Running) | None => return, Some(State::Stopped) => start(name), Some(State::Changing) => {} }
        if Instant::now() >= end { return }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn service<T>(name: &str, access: u32, f: impl FnOnce(SC_HANDLE) -> Result<T>) -> Result<T> {
    unsafe {
        let all = OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?;
        let r = OpenServiceW(all, &HSTRING::from(name), access).and_then(|s| { let r = f(s); let _ = CloseServiceHandle(s); r });
        let _ = CloseServiceHandle(all);
        r
    }
}

/// None = there is no such service here.
fn state(name: &str) -> Option<State> {
    let mut now = SERVICE_STATUS::default();
    service(name, SERVICE_QUERY_STATUS, |s| unsafe { QueryServiceStatus(s, &mut now) }).ok()?;
    Some(match now.dwCurrentState { SERVICE_RUNNING => State::Running, SERVICE_STOPPED => State::Stopped, _ => State::Changing })
}

/// Windows refuses while another running service needs it: then it is left alone.
fn ask_to_stop(name: &str) -> bool { service(name, SERVICE_STOP, |s| unsafe { ControlService(s, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default()) }).is_ok() }

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn only_harmless_services_are_on_the_list() {
        for n in ["SysMain", "ClickToRunSvc", "WinDefend", "mpssvc", "Audiosrv", "AudioEndpointBuilder", "Dhcp", "Dnscache", "GamingServices", "XblAuthManager", "Steam Client Service", "TermService", "TeamViewer", "Tailscale", "SunshineService", "wuauserv", "BITS", "DoSvc", "LenovoVantageService", "NVDisplay.ContainerLocalSystem", "hidserv", "bthserv"] {
            assert!(GROUPS.iter().all(|g| !g.2.contains(&n)), "{n}");
        }
    }

    #[test]
    fn a_service_that_is_still_stopping_is_started_once_it_has_stopped() {
        let (turn, starts) = (Cell::new(0), RefCell::new(vec![]));
        let state = |_: &str| { turn.set(turn.get() + 1); Some(if !starts.borrow().is_empty() { State::Running } else if turn.get() < 3 { State::Changing } else { State::Stopped }) };
        bring_back("x", Instant::now() + Duration::from_secs(5), state, |n| starts.borrow_mut().push(n.to_string()));
        assert_eq!(*starts.borrow(), ["x"]);
    }

    #[test]
    fn what_did_not_come_back_is_counted() {
        let names: Vec<String> = ["a", "b", "gone"].map(String::from).into();
        let state = |n: &str| match n { "a" => Some(State::Running), "b" => Some(State::Stopped), _ => None };
        assert_eq!(missing(&names, Duration::ZERO, state), 1);
        assert_eq!(missing(&names[..1], Duration::ZERO, state), 0);
    }

    #[test]
    fn the_helper_takes_no_names_and_real_services_can_be_read() {
        for a in [&[][..], &["..\\x", "0"], &["1-a"], &["1-a", "WinDefend"], &["1-a", "0", "99"]] { assert_eq!(helper(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>()), 2, "{a:?}") }
        assert_eq!(chosen(&["1".into(), "15".into()]).unwrap(), ["Spooler", "AdobeARMservice", "AdobeUpdateService", "AGSService"]);
        assert_eq!((state("RpcSs"), state("no-such-service-gd")), (Some(State::Running), None));
        assert_eq!(read(r#"{"paused": ["a"]}"#), Some(vec!["a".to_string()]));
        assert_eq!(read(""), None);
    }
}
