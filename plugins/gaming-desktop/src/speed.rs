//! The internet speed test: Ookla's own Speedtest program (speedtest.net), installed by winget as `Ookla.Speedtest.CLI`. It
//! measures and tells a line of JSON at a time; this only listens. Its terms were accepted by the user when it was installed,
//! never by this program: without that it ends at once, and the tile says that the test did not finish.
use serde_json::Value;
use std::{
    io::{BufRead, BufReader}, os::windows::process::CommandExt, path::PathBuf, process::{Command, Stdio},
    sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{self, RecvTimeoutError}}, time::{Duration, Instant},
};

/// Without a word for so long, the connection is gone.
const SILENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage { #[default] Ping, Down, Up }

/// Milliseconds, and megabits a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading { pub stage: Stage, pub ping: Option<f32>, pub down: Option<f32>, pub up: Option<f32>, /// Of the whole test, 0 to 1.
    pub part: f32, /// Bytes, both ways.
    pub used: u64 }

#[derive(Clone, Debug, PartialEq)]
pub enum End { Done, Stopped, Failed, /// Speedtest is not on this PC.
    Missing }

#[derive(Clone, Debug)]
pub enum Msg { Now(Reading), End(End) }

/// Where winget puts it. Its folder's name goes on with the source it came from.
fn program() -> Option<PathBuf> {
    let packages = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WinGet\Packages");
    std::fs::read_dir(packages).ok()?.flatten().filter(|d| d.file_name().to_string_lossy().starts_with("Ookla.Speedtest.CLI_")).map(|d| d.path().join("speedtest.exe")).find(|p| p.is_file())
}

/// About 20 seconds. Tells how it goes, and always an `End` last.
pub fn run(stop: &AtomicBool, tell: &dyn Fn(Msg)) { tell(Msg::End(follow(stop, tell))) }

fn follow(stop: &AtomicBool, tell: &dyn Fn(Msg)) -> End {
    if stop.load(Relaxed) { return End::Stopped }
    let Some(exe) = program() else { return End::Missing };
    let child = Command::new(exe).args(["--format=jsonl", "--progress=yes", "--progress-update-interval=200"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn();
    let Ok(mut child) = child else { return End::Failed };
    let (send, lines) = mpsc::channel();
    let out = child.stdout.take();
    std::thread::spawn(move || for l in out.into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) { if send.send(l).is_err() { break } });
    let (mut r, mut heard) = (Reading::default(), Instant::now());
    let end = loop {
        if stop.load(Relaxed) { break End::Stopped }
        match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(l) => {
                heard = Instant::now();
                let done = read(&mut r, &l);
                tell(Msg::Now(r));
                if done { break End::Done }
            }
            Err(RecvTimeoutError::Timeout) if heard.elapsed() < SILENCE => {}
            Err(_) => break End::Failed,
        }
    };
    let _ = child.kill(); // after the result there is nothing left to do for it
    let _ = child.wait();
    end
}

/// Takes in one line. True = it was the result.
fn read(r: &mut Reading, line: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return false };
    let (kind, number) = (v["type"].as_str().unwrap_or(""), |a: &str, b: &str| v[a][b].as_f64().map(|n| n as f32));
    let speed = |way: &str| number(way, "bandwidth").map(|b| b * 8.0 / 1e6); // told in bytes
    let bytes = |way: &str| v[way]["bytes"].as_u64().unwrap_or(0);
    let part = number(kind, "progress").unwrap_or(0.0);
    match kind {
        "ping" => (r.stage, r.ping, r.part) = (Stage::Ping, number("ping", "latency"), 0.06 * part),
        "download" => (r.stage, r.down, r.part, r.used) = (Stage::Down, speed(kind), 0.06 + 0.47 * part, bytes(kind)),
        "upload" => {
            if r.stage != Stage::Up { r.used += bytes(kind) }
            (r.stage, r.up, r.part) = (Stage::Up, speed(kind), 0.53 + 0.47 * part);
        }
        "result" => {
            (r.ping, r.down, r.up) = (number("ping", "latency"), speed("download"), speed("upload"));
            (r.part, r.used) = (1.0, bytes("download") + bytes("upload"));
            return r.down.is_some() && r.up.is_some();
        }
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_a_test_become_its_result() {
        let mut r = Reading::default();
        assert!(!read(&mut r, r#"{"type":"testStart","server":{"name":"Blue","location":"Miami, FL"}}"#));
        assert!(!read(&mut r, r#"{"type":"ping","ping":{"jitter":0.0,"latency":14.007,"progress":0.2}}"#));
        assert_eq!(r.ping, Some(14.007));
        assert!(!read(&mut r, r#"{"type":"download","download":{"bandwidth":12500000,"bytes":500,"elapsed":1,"progress":1.0}}"#));
        assert_eq!((r.stage, r.down, r.used), (Stage::Down, Some(100.0), 500));
        assert!(!read(&mut r, r#"{"type":"upload","upload":{"bandwidth":2500000,"bytes":7,"elapsed":1,"progress":0.5}}"#));
        assert_eq!((r.stage, r.up), (Stage::Up, Some(20.0)));
        assert!(!read(&mut r, "no json") && !read(&mut r, r#"{"type":"log","level":"error","message":"x"}"#));
        assert!(read(&mut r, r#"{"type":"result","ping":{"latency":12.5},"download":{"bandwidth":12500000,"bytes":600},"upload":{"bandwidth":5000000,"bytes":400}}"#));
        assert_eq!((r.ping, r.down, r.up, r.used, r.part), (Some(12.5), Some(100.0), Some(40.0), 1000, 1.0));
    }

    #[test]
    fn a_test_stopped_early_starts_nothing() {
        let heard = std::sync::Mutex::new(vec![]);
        run(&AtomicBool::new(true), &|m| heard.lock().unwrap().push(m));
        assert!(matches!(heard.into_inner().unwrap()[..], [Msg::End(End::Stopped)]));
    }

    /// By hand: needs Speedtest and the internet.
    #[test]
    #[ignore]
    fn a_real_test_is_stopped_in_the_middle() {
        let (stop, heard) = (AtomicBool::new(false), std::sync::Mutex::new(vec![]));
        let from = Instant::now();
        run(&stop, &|m| { if matches!(&m, Msg::Now(r) if r.stage == Stage::Down) { stop.store(true, Relaxed) } heard.lock().unwrap().push(m) });
        assert!(matches!(heard.into_inner().unwrap().last(), Some(Msg::End(End::Stopped))) && from.elapsed() < Duration::from_secs(15));
    }
}
