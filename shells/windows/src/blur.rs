//! The blur under the open panel (docs/design/IDENTITY.md section 9).
//!
//! The shell copies the desktop under the panel once, shrinks it and blurs it
//! here. Plain Rust on a BGRA image, so it tests on every OS.

/// The copy is this many times smaller than the panel: the blur is cheap, and
/// the panel stretches it back with smooth filtering.
pub const SHRINK: u32 = 4;
/// Box radius in shrunk pixels, and how many passes: three box passes
/// approximate a gaussian.
pub const RADIUS: usize = 3;
pub const PASSES: usize = 3;

/// Blurs `px` (`w` by `h`, 4 bytes a pixel, rows packed) in place, and makes
/// every pixel opaque. Edges repeat their last pixel.
pub fn blur(px: &mut [u8], w: usize, h: usize) {
    assert_eq!(px.len(), w * h * 4, "the image must be w x h x 4 bytes");
    if w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0u8; px.len()];
    for _ in 0..PASSES {
        // Horizontal into tmp, then vertical back into px.
        line_pass(px, &mut tmp, w, h, 4, w * 4);
        line_pass(&tmp, px, h, w, w * 4, 4);
    }
    let (pixels, _) = px.as_chunks_mut::<4>();
    for p in pixels {
        p[3] = 255;
    }
}

/// One box blur along `len` pixels, for each of `lines` lines. `step` is the
/// distance in bytes between two pixels of a line, `stride` between two lines.
fn line_pass(src: &[u8], dst: &mut [u8], len: usize, lines: usize, step: usize, stride: usize) {
    let r = RADIUS as isize;
    let div = (2 * RADIUS + 1) as i32;
    for line in 0..lines {
        for c in 0..3 {
            let at = |i: isize| -> i32 {
                let i = i.clamp(0, len as isize - 1) as usize;
                src[line * stride + i * step + c] as i32
            };
            let mut sum: i32 = (-r..=r).map(at).sum();
            for i in 0..len {
                dst[line * stride + i * step + c] = (sum / div) as u8;
                sum += at(i as isize + r + 1) - at(i as isize - r);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, v: u8) -> Vec<u8> {
        let mut px = vec![v; w * h * 4];
        for p in px.as_chunks_mut::<4>().0 {
            p[3] = 0;
        }
        px
    }

    #[test]
    fn a_flat_image_stays_flat_and_becomes_opaque() {
        let mut px = solid(20, 10, 90);
        blur(&mut px, 20, 10);
        for p in px.as_chunks::<4>().0 {
            assert_eq!(p, &[90, 90, 90, 255]);
        }
    }

    #[test]
    fn a_bright_pixel_spreads_and_loses_strength() {
        let (w, h) = (21, 21);
        let mut px = solid(w, h, 0);
        let at = |x: usize, y: usize| (y * w + x) * 4;
        px[at(10, 10)] = 255;
        blur(&mut px, w, h);
        let centre = px[at(10, 10)];
        assert!(centre > 0 && centre < 40, "centre {centre}");
        assert!(px[at(12, 10)] > 0, "the neighbours take some of it");
        assert!(px[at(10, 13)] > 0, "also along the other axis");
        assert_eq!(px[at(0, 0)], 0, "far away stays dark");
    }

    #[test]
    fn the_mean_is_kept_when_edges_are_flat() {
        // A left half at 0 and a right half at 200 stays a smooth ramp whose
        // ends keep their values: edges repeat, nothing darkens or brightens.
        let (w, h) = (40, 4);
        let mut px = solid(w, h, 0);
        for y in 0..h {
            for x in w / 2..w {
                px[(y * w + x) * 4] = 200;
            }
        }
        blur(&mut px, w, h);
        assert_eq!(px[0], 0);
        assert_eq!(px[(w - 1) * 4], 200);
        let mid = px[(w / 2) * 4];
        assert!((60..140).contains(&mid), "mid {mid}");
    }

    #[test]
    fn an_empty_image_is_left_alone() {
        let mut px: Vec<u8> = Vec::new();
        blur(&mut px, 0, 0);
        assert!(px.is_empty());
    }
}
