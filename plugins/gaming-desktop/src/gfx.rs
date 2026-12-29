//! Direct2D on a Direct3D 11 device, the way view-bar-spotify draws, with a flip-model swap chain. Everything is drawn in
//! units of a 1080-pixel-high screen; the scale turns them into pixels, so text and edges stay sharp at 1440p and 4K.
mod layer;

use crate::ui::nav::R;
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectWrite::*, Dxgi::{Common::*, *}},
    },
    core::{Interface, PCWSTR, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u32, pub f32);
pub const fn rgb(c: u32) -> Color { Color(c, 1.0) }
impl Color {
    pub fn a(self, a: f32) -> Color { Color(self.0, self.1 * a) }
    /// `t` of the way to `o`.
    pub fn to(self, o: Color, t: f32) -> Color {
        let ch = |s: u32| { let (a, b) = ((self.0 >> s & 255) as f32, (o.0 >> s & 255) as f32); ((a + (b - a) * t).round() as u32) << s };
        Color(ch(16) | ch(8) | ch(0), self.1 + (o.1 - self.1) * t)
    }
    fn f(self) -> D2D1_COLOR_F { let c = |s: u32| (self.0 >> s & 255) as f32 / 255.0; D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a: self.1.clamp(0.0, 1.0) } }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align { Left, Center, Right }

/// Weight, size (tenths) and family of a text; `Icon` is Windows' own symbol font.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Font { size: u16, weight: u16, icon: bool }
pub const fn regular(size: u16) -> Font { Font { size: size * 10, weight: 400, icon: false } }
pub const fn semibold(size: u16) -> Font { Font { size: size * 10, weight: 600, icon: false } }
pub const fn bold(size: u16) -> Font { Font { size: size * 10, weight: 700, icon: false } }
pub const fn symbols(size: u16) -> Font { Font { size: size * 10, weight: 400, icon: true } }

pub type Bitmap = ID2D1Bitmap1;
/// Text, font, width (tenths), alignment.
type LayoutKey = (String, Font, u32, Align);

pub struct Gfx {
    pub d3d: ID3D11Device,
    d2d: ID2D1Device,
    write: IDWriteFactory,
    formats: RefCell<HashMap<Font, IDWriteTextFormat>>,
    layouts: RefCell<HashMap<LayoutKey, IDWriteTextLayout>>,
}

const BGRA: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let open = |kind| {
                let mut d = None;
                let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
                D3D11CreateDevice(None, kind, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut d), None, None).map(|_| d.unwrap())
            };
            let d3d = open(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| open(D3D_DRIVER_TYPE_WARP))?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            let _ = dxgi.SetGPUThreadPriority(-2); // a game starting beside us comes first
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?;
            d2d.SetMaximumTextureMemory(64 << 20);
            Ok(Gfx { d3d, d2d, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, formats: Default::default(), layouts: Default::default() })
        }
    }

    pub fn context(&self) -> Result<ID2D1DeviceContext> {
        unsafe {
            let c = self.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(c)
        }
    }

    /// Hands back what the driver keeps for later: called when the window hides or a game takes the screen.
    pub fn trim(&self) {
        self.layouts.borrow_mut().clear();
        unsafe {
            self.d2d.ClearResources(0);
            if let Ok(c) = self.d3d.GetImmediateContext() { c.ClearState(); c.Flush(); }
            if let Ok(d) = self.d3d.cast::<IDXGIDevice3>() { d.Trim() }
        }
    }

    /// False after a driver update or reset: everything made from this device is gone.
    pub fn alive(&self) -> bool { unsafe { self.d3d.GetDeviceRemovedReason().is_ok() } }

    fn format(&self, f: Font) -> Result<IDWriteTextFormat> {
        if let Some(t) = self.formats.borrow().get(&f) { return Ok(t.clone()) }
        let make = |family: PCWSTR| unsafe { self.write.CreateTextFormat(family, None, DWRITE_FONT_WEIGHT(f.weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, f.size as f32 / 10.0, w!("en-us")) };
        let t = make(if f.icon { w!("Segoe Fluent Icons") } else { w!("Segoe UI Variable Text") })?;
        unsafe {
            t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.write.CreateEllipsisTrimmingSign(&t)?;
            t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
        }
        self.formats.borrow_mut().insert(f, t.clone());
        Ok(t)
    }

    fn layout(&self, s: &str, f: Font, width: f32, align: Align) -> Result<IDWriteTextLayout> {
        let key = (s.to_string(), f, (width * 10.0) as u32, align);
        if let Some(l) = self.layouts.borrow().get(&key) { return Ok(l.clone()) }
        let text: Vec<u16> = s.encode_utf16().collect();
        let l = unsafe { self.write.CreateTextLayout(&text, &self.format(f)?, width.max(0.0), 4000.0)? };
        unsafe { l.SetTextAlignment(match align { Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING })? }
        let mut all = self.layouts.borrow_mut();
        if all.len() > 800 { all.clear() }
        all.insert(key, l.clone());
        Ok(l)
    }

    pub fn text_width(&self, s: &str, f: Font) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        self.layout(s, f, 4000.0, Align::Left).and_then(|l| unsafe { l.GetMetrics(&mut m) }).map_or(0.0, |_| m.widthIncludingTrailingWhitespace)
    }
}

/// A picture on its way to the screen: premultiplied BGRA.
pub struct Pixels { pub w: u32, pub h: u32, pub px: Vec<u8> }

/// What a window (or, for screenshots, a plain picture) is drawn on.
pub struct Surface { pub ctx: ID2D1DeviceContext, swap: Option<IDXGISwapChain1>, back: Option<ID2D1Bitmap1>, layer: Option<layer::Layer>, pub w: u32, pub h: u32 }

impl Surface {
    pub fn window(g: &Gfx, h: HWND, wd: u32, ht: u32) -> Result<Surface> {
        unsafe {
            let dxgi: IDXGIFactory2 = g.d3d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 {
                Width: wd, Height: ht, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2,
                Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default()
            };
            let swap = dxgi.CreateSwapChainForHwnd(&g.d3d, h, &d, None, None)?;
            let _ = dxgi.MakeWindowAssociation(h, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES);
            let mut s = Surface { ctx: g.context()?, swap: Some(swap), back: None, layer: None, w: wd, h: ht };
            s.bind()?;
            Ok(s)
        }
    }

    pub fn picture(g: &Gfx, wd: u32, ht: u32) -> Result<Surface> {
        let ctx = g.context()?;
        let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
        let back = unsafe { ctx.CreateBitmap(D2D_SIZE_U { width: wd, height: ht }, None, 0, &p)? };
        unsafe { ctx.SetTarget(&back) };
        Ok(Surface { ctx, swap: None, back: Some(back), layer: None, w: wd, h: ht })
    }

    fn bind(&mut self) -> Result<()> {
        let Some(swap) = &self.swap else { return Ok(()) };
        unsafe {
            let s: IDXGISurface = swap.GetBuffer(0)?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: if self.layer.is_some() { BGRA } else { D2D1_PIXEL_FORMAT { alphaMode: D2D1_ALPHA_MODE_IGNORE, ..BGRA } }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let b = self.ctx.CreateBitmapFromDxgiSurface(&s, Some(&p))?;
            self.ctx.SetTarget(&b);
            self.back = Some(b);
        }
        Ok(())
    }

    pub fn resize(&mut self, wd: u32, ht: u32) -> Result<()> {
        if (wd, ht) == (self.w, self.h) || wd == 0 || ht == 0 { return Ok(()) }
        (self.w, self.h) = (wd, ht);
        unsafe { self.ctx.SetTarget(None) };
        self.back = None;
        if let Some(s) = &self.swap { unsafe { s.ResizeBuffers(0, wd, ht, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))? } }
        self.bind()
    }

    /// One frame. An error means the device is gone and has to be made again.
    pub fn frame(&self, g: &Gfx, scale: f32, draw: impl FnOnce(&Canvas)) -> Result<()> {
        unsafe {
            self.ctx.BeginDraw();
            let c = Canvas { g, ctx: &self.ctx, scale, brush: self.ctx.CreateSolidColorBrush(&rgb(0).f(), None)? };
            c.shift(0.0, 0.0);
            if self.layer.is_some() { c.clear(Color(0, 0.0)) }
            draw(&c);
            self.ctx.EndDraw(None, None)?;
            match &self.swap { Some(s) => s.Present(1, DXGI_PRESENT(0)).ok(), None => Ok(()) }
        }
    }

    /// The finished picture, for screenshots.
    pub fn pixels(&self) -> Result<Pixels> {
        let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
        unsafe {
            let copy = self.ctx.CreateBitmap(D2D_SIZE_U { width: self.w, height: self.h }, None, 0, &p)?;
            copy.CopyFromBitmap(None, self.back.as_ref().unwrap(), None)?;
            let m = copy.Map(D2D1_MAP_OPTIONS_READ)?;
            let row = |y: u32| std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), self.w as usize * 4);
            let px = (0..self.h).flat_map(|y| row(y).iter().copied()).collect();
            copy.Unmap()?;
            Ok(Pixels { w: self.w, h: self.h, px })
        }
    }
}

pub struct Canvas<'a> { pub g: &'a Gfx, pub ctx: &'a ID2D1DeviceContext, pub scale: f32, brush: ID2D1SolidColorBrush }

fn rf(r: R) -> D2D_RECT_F { D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() } }
fn rr(r: R, k: f32) -> D2D1_ROUNDED_RECT { D2D1_ROUNDED_RECT { rect: rf(r), radiusX: k, radiusY: k } }

impl Canvas<'_> {
    fn ink(&self, c: Color) -> &ID2D1SolidColorBrush { unsafe { self.brush.SetColor(&c.f()) }; &self.brush }
    /// Moves everything drawn next (a page sliding in).
    pub fn shift(&self, x: f32, y: f32) { let s = self.scale; unsafe { self.ctx.SetTransform(&Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: x * s, M32: y * s }) } }
    pub fn clear(&self, c: Color) { unsafe { self.ctx.Clear(Some(&c.f())) } }
    pub fn fill(&self, r: R, k: f32, c: Color) { if c.1 > 0.0 { unsafe { self.ctx.FillRoundedRectangle(&rr(r, k), self.ink(c)) } } }
    /// A line just inside the edge.
    pub fn line(&self, r: R, k: f32, c: Color, w: f32) { if c.1 > 0.0 { unsafe { self.ctx.DrawRoundedRectangle(&rr(r.grow(-w / 2.0), (k - w / 2.0).max(0.0)), self.ink(c), w, None) } } }

    /// Text on one line, centred in the height of `r`, cut with dots when it is too long.
    pub fn text(&self, s: &str, r: R, f: Font, c: Color, align: Align) {
        if s.is_empty() || r.w <= 0.0 || c.1 <= 0.0 { return }
        let Ok(l) = self.g.layout(s, f, r.w, align) else { return };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = l.GetMetrics(&mut m);
            self.ctx.DrawTextLayout(Vector2 { X: r.x, Y: r.y + (r.h - m.height) / 2.0 }, &l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }
    pub fn icon(&self, code: char, r: R, size: u16, c: Color) { self.text(code.encode_utf8(&mut [0; 4]), r, symbols(size), c, Align::Center) }

    /// Until `close`, nothing is drawn outside `r`.
    pub fn open(&self, r: R) { unsafe { self.ctx.PushAxisAlignedClip(&rf(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) } }
    pub fn close(&self) { unsafe { self.ctx.PopAxisAlignedClip() } }

    /// What is drawn until `close_faded` shows through as one: `a` 0 to 1.
    pub fn open_faded(&self, r: R, a: f32) {
        let p = D2D1_LAYER_PARAMETERS1 { contentBounds: rf(r), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: a.clamp(0.0, 1.0), ..Default::default() };
        unsafe { self.ctx.PushLayer(&p, None) }
    }
    pub fn close_faded(&self) { unsafe { self.ctx.PopLayer() } }

    pub fn upload(&self, p: &Pixels) -> Option<Bitmap> {
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        unsafe { self.ctx.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.px.as_ptr().cast()), p.w * 4, &props).ok() }
    }

    /// The picture filling `r` with rounded corners, its middle kept (`focus` 0 = its top) when the shapes differ.
    pub fn image(&self, b: &Bitmap, r: R, k: f32, alpha: f32, zoom: f32, focus: f32) { self.part(b, r, r, k, alpha, zoom, focus) }

    /// Of a picture that would fill `all`, the part inside `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn part(&self, b: &Bitmap, r: R, out: R, k: f32, alpha: f32, zoom: f32, focus: f32) {
        let size = unsafe { b.GetSize() };
        let s = (r.w / size.width).max(r.h / size.height) * zoom;
        let m = Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: r.x + (r.w - size.width * s) / 2.0, M32: r.y + (r.h - size.height * s) * focus };
        let how = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
        let look = D2D1_BRUSH_PROPERTIES { opacity: alpha, transform: m };
        unsafe { if let Ok(brush) = self.ctx.CreateBitmapBrush(b, Some(&how), Some(&look)) { self.ctx.FillRoundedRectangle(&rr(out, k), &brush) } }
    }

    /// From colour to colour along x (`side`) or y.
    pub fn fade(&self, r: R, k: f32, stops: &[(f32, Color)], side: bool) {
        let s: Vec<_> = stops.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: c.f() }).collect();
        let end = if side { Vector2 { X: r.right(), Y: r.y } } else { Vector2 { X: r.x, Y: r.bottom() } };
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: r.x, Y: r.y }, endPoint: end };
        unsafe {
            let rt: &ID2D1RenderTarget = self.ctx;
            let Ok(s) = rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            if let Ok(b) = rt.CreateLinearGradientBrush(&line, None, &s) { self.ctx.FillRoundedRectangle(&rr(r, k), &b) }
        }
    }

    /// A line through the points with its area shaded down to the bottom of `r`.
    pub fn plot(&self, r: R, points: &[(f32, f32)], c: Color) {
        let v = |p: (f32, f32)| Vector2 { X: p.0, Y: p.1 };
        let [first, rest @ .., last] = points else { return };
        let shape = |area: bool| -> Result<ID2D1PathGeometry> {
            unsafe {
                let g = self.ctx.GetFactory()?.CreatePathGeometry()?;
                let s = g.Open()?;
                s.BeginFigure(v(if area { (first.0, r.bottom()) } else { *first }), if area { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                if area { s.AddLine(v(*first)) }
                for p in rest { s.AddLine(v(*p)) }
                s.AddLine(v(*last));
                if area { s.AddLine(v((last.0, r.bottom()))) }
                s.EndFigure(if area { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                s.Close()?;
                Ok(g)
            }
        };
        unsafe {
            if let Ok(g) = shape(true) { self.ctx.FillGeometry(&g, self.ink(c.a(0.14)), None) }
            if let Ok(g) = shape(false) { self.ctx.DrawGeometry(&g, self.ink(c), 2.0, None) }
        }
    }

    pub fn dot(&self, x: f32, y: f32, radius: f32, c: Color) { self.fill(R::new(x - radius, y - radius, radius * 2.0, radius * 2.0), radius, c) }
}
