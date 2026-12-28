//! Where the focus goes when the D-pad, the stick or an arrow key points somewhere. No Windows calls.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
    pub fn right(self) -> f32 { self.x + self.w }
    pub fn bottom(self) -> f32 { self.y + self.h }
    pub fn has(self, x: f32, y: f32) -> bool { x >= self.x && x < self.right() && y >= self.y && y < self.bottom() }
    pub fn grow(self, d: f32) -> R { R::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d) }
    pub fn cut(self, o: R) -> R {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        R::new(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir { Left, Right, Up, Down }

/// The nearest item in that direction. Along the axis counts once, sideways distance twice; items that share the row (or
/// the column) win over ones that only lie nearer diagonally. None = stay.
pub fn next(from: R, dir: Dir, items: &[R]) -> Option<usize> {
    let horizontal = matches!(dir, Dir::Left | Dir::Right);
    let mut best: Option<(f32, usize)> = None;
    for (i, r) in items.iter().enumerate() {
        let ahead = match dir {
            Dir::Left => from.x - r.right(),
            Dir::Right => r.x - from.right(),
            Dir::Up => from.y - r.bottom(),
            Dir::Down => r.y - from.bottom(),
        };
        if ahead < -4.0 { continue }
        let (a0, a1, b0, b1) = if horizontal { (from.y, from.bottom(), r.y, r.bottom()) } else { (from.x, from.right(), r.x, r.right()) };
        let gap = (b0 - a1).max(a0 - b1).max(0.0);
        if horizontal && gap > 0.0 { continue } // left and right never leave the row: that is what up and down are for
        let start = if horizontal { (r.y - from.y).abs() } else { (r.x - from.x).abs() };
        let score = ahead.max(0.0) + gap * 2.0 + start * 0.15;
        if best.is_none_or(|(s, _)| score < s) { best = Some((score, i)) }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_along_rows_and_between_them() {
        let cards: Vec<R> = (0..8).map(|i| R::new(300.0 + (i % 4) as f32 * 200.0, 500.0 + (i / 4) as f32 * 300.0, 180.0, 270.0)).collect();
        assert_eq!(next(cards[0], Dir::Right, &cards), Some(1));
        assert_eq!(next(cards[3], Dir::Right, &cards), None, "the end of a row stays");
        assert_eq!(next(cards[2], Dir::Down, &cards), Some(6));
        assert_eq!(next(cards[6], Dir::Up, &cards), Some(2));
        assert_eq!(next(cards[1], Dir::Left, &cards), Some(0));
    }

    #[test]
    fn reaches_the_sidebar_and_returns() {
        let items = [R::new(16.0, 100.0, 230.0, 44.0), R::new(16.0, 148.0, 230.0, 44.0), R::new(300.0, 96.0, 1500.0, 420.0)];
        assert_eq!(next(items[2], Dir::Left, &items), Some(0));
        assert_eq!(next(items[1], Dir::Right, &items), Some(2));
        assert_eq!(next(items[0], Dir::Down, &items), Some(1));
    }

    #[test]
    fn cutting_never_gives_a_negative_size() {
        assert_eq!(R::new(0.0, 0.0, 10.0, 10.0).cut(R::new(50.0, 50.0, 5.0, 5.0)).w, 0.0);
    }
}
