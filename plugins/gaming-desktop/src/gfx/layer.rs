//! A window that lets through what is behind it: its swap chain is handed to Windows' compositor with its transparency.
use super::*;
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};

/// Shows as long as it is kept.
pub struct Layer { _device: IDCompositionDevice, _target: IDCompositionTarget, _visual: IDCompositionVisual }

impl Surface {
    /// For a window made with `WS_EX_NOREDIRECTIONBITMAP`.
    pub fn floating(g: &Gfx, h: HWND, wd: u32, ht: u32) -> Result<Surface> {
        unsafe {
            let device: IDXGIDevice = g.d3d.cast()?;
            let factory: IDXGIFactory2 = device.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 {
                Width: wd, Height: ht, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
            };
            let swap = factory.CreateSwapChainForComposition(&g.d3d, &d, None)?;
            let comp: IDCompositionDevice = DCompositionCreateDevice(&device)?;
            let (target, visual) = (comp.CreateTargetForHwnd(h, true)?, comp.CreateVisual()?);
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            comp.Commit()?;
            let mut s = Surface { ctx: g.context()?, swap: Some(swap), back: None, layer: Some(Layer { _device: comp, _target: target, _visual: visual }), w: wd, h: ht };
            s.bind()?;
            Ok(s)
        }
    }
}
