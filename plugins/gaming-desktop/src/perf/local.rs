//! Processor load, memory and the graphics card: readable by every program. The card is asked through NVIDIA's own library
//! (part of the driver); without one there is simply no reading.
use super::Gpu;
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{FILETIME, HMODULE},
        System::{LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW}, SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes},
    },
    core::{PCSTR, s, w},
};

#[derive(Default)]
pub struct Local { last: Option<(Instant, Times)>, card: Option<Option<Nvml>> }

#[derive(Clone, Copy, Debug, Default)]
struct Times { idle: u64, all: u64 }

fn times() -> Times {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)); }
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Times { idle: n(i), all: n(k) + n(u) } // the kernel's time includes the idle time
}

fn load(a: Times, b: Times) -> f32 {
    let (idle, all) = (b.idle.saturating_sub(a.idle) as f32, b.all.saturating_sub(a.all) as f32);
    if all <= 0.0 { 0.0 } else { ((1.0 - idle / all) * 100.0).clamp(0.0, 100.0) }
}

impl Local {
    /// Percent since the last call; after a pause, of the next quarter of a second.
    pub fn cpu(&mut self) -> f32 {
        let from = match self.last {
            Some((at, t)) if (200..3000).contains(&at.elapsed().as_millis()) => t,
            _ => { let t = times(); std::thread::sleep(Duration::from_millis(250)); t }
        };
        let now = times();
        self.last = Some((Instant::now(), now));
        load(from, now)
    }

    pub fn gpu(&mut self) -> Option<Gpu> { self.card.get_or_insert_with(Nvml::open).as_ref().map(Nvml::read) }
}

/// Used and all, in bytes.
pub fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { let _ = GlobalMemoryStatusEx(&mut m); }
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

type Read<T> = unsafe extern "C" fn(usize, *mut T) -> i32;

struct Nvml { card: usize, name: String, load: Read<[u32; 2]>, memory: Read<[u64; 3]>, temp: unsafe extern "C" fn(usize, u32, *mut u32) -> i32 }

impl Nvml {
    /// Stays loaded until the program ends.
    fn open() -> Option<Nvml> {
        unsafe {
            let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            unsafe fn get<F: Copy>(lib: HMODULE, name: PCSTR) -> Option<F> {
                const { assert!(size_of::<F>() == size_of::<usize>()) }
                unsafe { GetProcAddress(lib, name).map(|f| std::mem::transmute_copy::<_, F>(&f)) }
            }
            let init: unsafe extern "C" fn() -> i32 = get(lib, s!("nvmlInit_v2"))?;
            let first: unsafe extern "C" fn(u32, *mut usize) -> i32 = get(lib, s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let title: unsafe extern "C" fn(usize, *mut u8, u32) -> i32 = get(lib, s!("nvmlDeviceGetName"))?;
            let (load, memory, temp) = (get(lib, s!("nvmlDeviceGetUtilizationRates"))?, get(lib, s!("nvmlDeviceGetMemoryInfo"))?, get(lib, s!("nvmlDeviceGetTemperature"))?);
            let (mut card, mut name) = (0, [0u8; 96]);
            if init() != 0 || first(0, &mut card) != 0 { return None }
            title(card, name.as_mut_ptr(), 96);
            let n = name.iter().position(|b| *b == 0).unwrap_or(0);
            Some(Nvml { card, name: String::from_utf8_lossy(&name[..n]).into_owned(), load, memory, temp })
        }
    }

    fn read(&self) -> Gpu {
        let (mut load, mut memory, mut temp) = ([0; 2], [0; 3], 0);
        unsafe {
            let load = ((self.load)(self.card, &mut load) == 0).then_some(load[0] as f32);
            let [total, _, used] = if (self.memory)(self.card, &mut memory) == 0 { memory } else { [0; 3] };
            let temp = ((self.temp)(self.card, 0, &mut temp) == 0).then_some(temp as f32);
            Gpu { name: self.name.clone(), load, temp, used, total }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_the_time_that_was_not_idle() {
        let t = |idle, all| Times { idle, all };
        assert_eq!(load(t(100, 200), t(175, 300)), 25.0);
        assert_eq!(load(t(1, 1), t(1, 1)), 0.0);
    }

    #[test]
    fn this_pc_can_be_read() {
        let mut l = Local::default();
        assert!((0.0..=100.0).contains(&l.cpu()));
        let (used, total) = memory();
        assert!(used > 0 && used < total);
        if let Some(g) = l.gpu() { assert!(!g.name.is_empty() && g.used <= g.total && g.temp.is_none_or(|t| (5.0..120.0).contains(&t)), "{g:?}") }
    }
}
