//! Pictures: found, fetched when allowed, shrunk to the size they are shown at, on two quiet threads. Downloads and
//! program icons are kept in `%LOCALAPPDATA%\GamingDesktop\gaming\art`; pictures Steam already keeps are read from there.
use crate::{backdrop, gfx::Pixels, model::Art};
use std::{collections::HashSet, fs, hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc}, time::Duration};
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE, SIZE},
        Graphics::{Gdi::{DeleteObject, HPALETTE}, Imaging::*},
        System::{Com::*, Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL}},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY},
    },
    core::{HSTRING, Interface, Result},
};

/// The picture's place in the interface and the size it is wanted in, in pixels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key { pub id: String, pub w: u32, pub h: u32 }
pub struct Done { pub key: Key, pub pixels: Option<Pixels>, /// Only the program's icon was found: shown small on a plain card.
    pub icon: bool }

pub struct Loader { send: mpsc::Sender<(Key, Art)>, pub done: mpsc::Receiver<Done>, asked: HashSet<Key>, pub online: Arc<AtomicBool> }

impl Loader {
    /// `wake` runs on a loader thread after each picture.
    pub fn new(online: bool, wake: impl Fn() + Send + Sync + 'static) -> Loader {
        let (send, jobs) = mpsc::channel::<(Key, Art)>();
        let (out, done) = mpsc::channel();
        let (jobs, wake, online) = (Arc::new(Mutex::new(jobs)), Arc::new(wake), Arc::new(AtomicBool::new(online)));
        for _ in 0..2 {
            let (jobs, wake, out, online) = (jobs.clone(), wake.clone(), out.clone(), online.clone());
            std::thread::spawn(move || {
                unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
                loop {
                    let job = jobs.lock().unwrap().recv(); // ends with the window
                    let Ok((key, art)) = job else { return };
                    let (pixels, icon) = read(&key, &art, online.load(Relaxed));
                    if key.id.ends_with(backdrop::SCENE) {
                        // one reading of the file serves both
                        let glass = backdrop::glass_of(&key);
                        let pixels = pixels.as_ref().and_then(|p| shrink(p, glass.w, glass.h).ok()).map(backdrop::frost);
                        if out.send(Done { key: glass, pixels, icon }).is_err() { return }
                    }
                    if out.send(Done { key, pixels, icon }).is_err() { return }
                    wake();
                }
            });
        }
        Loader { send, done, asked: HashSet::new(), online }
    }
    pub fn ask(&mut self, key: &Key, art: &Art) { if self.asked.insert(key.clone()) { let _ = self.send.send((key.clone(), art.clone())); } }
    /// The pictures were thrown away (or the settings changed): asking again loads them again.
    pub fn forget(&mut self) { self.asked.clear() }
    /// Dropped: it may be asked for again.
    pub fn drop(&mut self, key: &Key) { self.asked.remove(key); }
    pub fn keep(&mut self, keys: Vec<Key>) { self.asked.extend(keys) }
    pub fn idle(&self, have: usize) -> bool { self.asked.len() <= have }
}

fn read(key: &Key, art: &Art, online: bool) -> (Option<Pixels>, bool) {
    for f in &art.files { if let Ok(p) = decode(f, key.w, key.h, true) { return (Some(p), false) } }
    if let Some(p) = art.url.as_deref().and_then(|u| cached(u, online)).and_then(|f| decode(&f, key.w, key.h, true).ok()) { return (Some(p), false) }
    let side = key.w.min(key.h).min(256);
    (art.icon.as_deref().and_then(|i| program_icon(i, side)), true)
}

pub fn folder() -> PathBuf { crate::settings::dir().join("art") }

fn cache_name(what: &str) -> PathBuf { let mut h = DefaultHasher::new(); what.hash(&mut h); folder().join(format!("{:016x}", h.finish())) }

/// The picture of an address, from the cache or fetched into it. That there is none is remembered for a week; a network that
/// failed is not.
fn cached(url: &str, online: bool) -> Option<PathBuf> {
    let file = cache_name(url);
    if file.is_file() { return Some(file) }
    let miss = file.with_extension("miss");
    if !online || miss.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(7 * 86_400))) { return None }
    fs::create_dir_all(folder()).ok()?;
    let got = match gog(url) { None => ask(url), Some((id, kind)) => gog_picture(id, kind).map_or(Err(true), |u| ask(&u)) };
    match got {
        Ok(b) if picture(&b) => { let new = file.with_extension("new"); fs::write(&new, b).ok()?; fs::rename(&new, &file).ok()?; Some(file) }
        Err(false) => None,
        _ => { let _ = fs::write(miss, ""); None }
    }
}

fn picture(b: &[u8]) -> bool { b.starts_with(&[0xff, 0xd8, 0xff]) || b.starts_with(b"\x89PNG\r\n") || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP")) }

/// Windows' own curl, as WinRust's store does: no TLS code of ours. Only https, also after a redirect.
pub fn fetch(url: &str) -> Option<Vec<u8>> { ask(url).ok() }

/// Err(true) = the server answered that there is nothing.
fn ask(url: &str) -> std::result::Result<Vec<u8>, bool> {
    use std::os::windows::process::CommandExt;
    if !url.starts_with("https://") { return Err(true) }
    let o = std::process::Command::new(winrust_common::launch::system_program("curl.exe"))
        .args(["-q", "-sSfL", "--proto", "=https", "--max-time", "20", "--max-filesize", "20000000", "--", url]).creation_flags(0x0800_0000).output().map_err(|_| false)?;
    if o.status.success() { Ok(o.stdout) } else { Err(o.status.code() == Some(22)) } // 22 = an HTTP error
}

/// `gog:<id>:<kind>`: GOG gives picture addresses through its public catalogue.
fn gog(url: &str) -> Option<(&str, &str)> { url.strip_prefix("gog:")?.split_once(':') }
fn gog_picture(id: &str, kind: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&fetch(&format!("https://api.gog.com/v2/games/{id}?locale=en-US"))?).ok()?;
    v["_links"][kind]["href"].as_str().map(str::to_string)
}

fn wic() -> Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }

/// Shrinks to just cover w x h (never enlarges) and cuts what sticks out.
fn decode(file: &Path, w: u32, h: u32, cover: bool) -> Result<Pixels> {
    unsafe {
        let f = wic()?;
        let frame = f.CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        pixels(&f, &frame.cast()?, w, h, cover)
    }
}

fn shrink(p: &Pixels, w: u32, h: u32) -> Result<Pixels> {
    unsafe { let f = wic()?; let b = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.px)?; pixels(&f, &b.cast()?, w, h, true) }
}

unsafe fn pixels(f: &IWICImagingFactory, src: &IWICBitmapSource, w: u32, h: u32, cover: bool) -> Result<Pixels> {
    unsafe {
        let (mut sw, mut sh) = (0, 0);
        src.GetSize(&mut sw, &mut sh)?;
        if sw == 0 || sh == 0 { return Err(windows::core::Error::empty()) }
        let (kx, ky) = (w as f64 / sw as f64, h as f64 / sh as f64);
        let k = if cover { kx.max(ky) } else { kx.min(ky) }.min(1.0);
        let (nw, nh) = (((sw as f64 * k).round() as u32).max(1), ((sh as f64 * k).round() as u32).max(1));
        // straight to premultiplied first: scaling before that gives dark edges round icons
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let scale = f.CreateBitmapScaler()?;
        scale.Initialize(&conv, nw, nh, WICBitmapInterpolationModeFant)?;
        let (cw, ch) = if cover { (nw.min(w), nh.min(h)) } else { (nw, nh) };
        let rect = WICRect { X: ((nw - cw) / 2) as i32, Y: ((nh - ch) / 2) as i32, Width: cw as i32, Height: ch as i32 };
        let mut px = vec![0u8; (cw * ch * 4) as usize];
        scale.CopyPixels(&rect, cw * 4, &mut px)?;
        Ok(Pixels { w: cw, h: ch, px })
    }
}

/// The icon Windows shows for a program, a shortcut or a Store app, kept as a PNG: asking the shell takes tens of milliseconds.
fn program_icon(what: &str, side: u32) -> Option<Pixels> {
    let changed = fs::metadata(what).and_then(|m| m.modified()).ok();
    let file = cache_name(&format!("{what}|{changed:?}|{side}|3")).with_extension("png");
    if let Ok(p) = decode(&file, side, side, false) { return Some(p) }
    let ask = if side <= 48 { 48 } else { 256 }; // the sizes programs really bring; scaling down here is smooth
    let p = unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(what), None).ok()?;
        let bmp = item.GetImage(SIZE { cx: ask, cy: ask }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let f = wic().ok()?;
        let r = f.CreateBitmapFromHBITMAP(bmp, HPALETTE::default(), WICBitmapUsePremultipliedAlpha).and_then(|b| pixels(&f, &b.cast()?, side, side, false));
        let _ = DeleteObject(bmp.into());
        r.ok()?
    };
    let _ = fs::create_dir_all(folder());
    // renamed into place: another copy of the program never reads half a file
    let new = file.with_extension(format!("{}.new", std::process::id()));
    if save_png(&new, &p).is_err() || fs::rename(&new, &file).is_err() { let _ = fs::remove_file(new); }
    Some(p)
}

pub fn save_png(file: &Path, p: &Pixels) -> Result<()> {
    unsafe {
        let f = wic()?;
        let out = f.CreateStream()?;
        out.InitializeFromFilename(&HSTRING::from(file), GENERIC_WRITE.0)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.unwrap();
        frame.Initialize(None)?;
        let src = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.px)?;
        frame.SetSize(p.w, p.h)?;
        let mut kind = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut kind)?;
        frame.WriteSource(&src, std::ptr::null())?;
        frame.Commit()?;
        e.Commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_shrunk_cut_and_never_enlarged() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let f = std::env::temp_dir().join(format!("gaming-desktop-art-{}.png", std::process::id()));
        let px = (0..400 * 200u32).flat_map(|_| [10u8, 20, 30, 255]).collect();
        save_png(&f, &Pixels { w: 400, h: 200, px }).unwrap();
        let p = decode(&f, 100, 100, true).unwrap();
        assert_eq!((p.w, p.h, p.px.len(), &p.px[..4]), (100, 100, 40_000, &[10u8, 20, 30, 255][..]));
        let p = decode(&f, 4000, 100, true).unwrap();
        assert_eq!((p.w, p.h), (400, 100));
        let p = decode(&f, 100, 100, false).unwrap();
        assert_eq!((p.w, p.h), (100, 50));
        fs::remove_file(f).unwrap();
    }

    #[test]
    fn only_pictures_over_https_are_kept() {
        assert!(fetch("http://example.com/x.jpg").is_none() && fetch("file:///c:/x").is_none());
        assert!(picture(&[0xff, 0xd8, 0xff, 0xe0]) && !picture(b"<html>") && !picture(b""));
        assert_eq!(gog("gog:12:boxArtImage"), Some(("12", "boxArtImage")));
        assert_eq!(gog("https://x/y"), None);
    }
}
