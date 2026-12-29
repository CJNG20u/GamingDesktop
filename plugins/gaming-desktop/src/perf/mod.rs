//! What the sidebar's tiles show, once a second: load, memory and the graphics card, which every program may read.
mod local;

use std::{sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}}, thread::Thread, time::{Duration, Instant}};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu { pub name: String, pub load: Option<f32>, pub temp: Option<f32>, pub used: u64, pub total: u64 }

#[derive(Clone, Debug, PartialEq)]
pub struct Sample { pub at: Instant, pub cpu: f32, pub used: u64, pub total: u64, pub gpu: Option<Gpu> }

pub type Tell = Arc<dyn Fn(Sample) + Send + Sync>;

pub struct Monitor { shown: Arc<AtomicBool>, tell: Tell, thread: Option<Thread> }

impl Monitor {
    pub fn new(tell: Tell) -> Monitor { Monitor { shown: Arc::default(), tell, thread: None } }

    /// The window came onto the screen or left it.
    pub fn watch(&mut self, seen: bool) {
        if self.shown.swap(seen, Relaxed) == seen || !seen { return }
        if let Some(t) = &self.thread { return t.unpark() }
        let (shown, tell) = (self.shown.clone(), self.tell.clone());
        self.thread = Some(std::thread::spawn(move || watch(&shown, &tell)).thread().clone());
    }
}

/// With nobody looking, this thread sleeps.
fn watch(shown: &AtomicBool, tell: &Tell) {
    let mut pc = local::Local::default();
    loop {
        if !shown.load(Relaxed) { std::thread::park(); continue }
        let cpu = pc.cpu();
        let (used, total) = local::memory();
        tell(Sample { at: Instant::now(), cpu, used, total, gpu: pc.gpu() });
        std::thread::park_timeout(Duration::from_secs(1));
    }
}
