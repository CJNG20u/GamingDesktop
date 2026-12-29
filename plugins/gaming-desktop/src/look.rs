//! The chosen colours. One program has one look, so it is kept here and not handed to every painter.
use crate::gfx::{Color, rgb};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Name, the darkest tone, panels, and panels under the pointer.
pub const THEMES: [(&str, u32, u32, u32); 4] = [("Midnight", 0x080b11, 0x18202b, 0x2c3746), ("Carbon", 0x0b0b0c, 0x1c1d1f, 0x303236), ("Ocean", 0x051018, 0x0f2534, 0x1d3e54), ("Ember", 0x120a0b, 0x2a1819, 0x452a2b)];
pub const ACCENTS: [(&str, u32); 6] = [("Green", 0x3ee07a), ("Blue", 0x4aa8ff), ("Purple", 0xa98bff), ("Orange", 0xffa24a), ("Pink", 0xff6fae), ("Teal", 0x35d6c8)];

static THEME: AtomicUsize = AtomicUsize::new(0);
static ACCENT: AtomicUsize = AtomicUsize::new(0);

pub fn choose(theme: usize, accent: usize) { THEME.store(theme.min(THEMES.len() - 1), Relaxed); ACCENT.store(accent.min(ACCENTS.len() - 1), Relaxed) }
fn theme() -> (&'static str, u32, u32, u32) { THEMES[THEME.load(Relaxed)] }
pub fn bg() -> Color { rgb(theme().1) }
pub fn panel() -> Color { Color(theme().2, 0.66) }
pub fn raised() -> Color { Color(theme().3, 0.82) }
/// Panels as glass is tinted, without their transparency.
pub fn tint() -> Color { rgb(theme().2) }
pub fn accent() -> Color { rgb(ACCENTS[ACCENT.load(Relaxed)].1) }
