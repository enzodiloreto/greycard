//! CPU optical highlight halation pass for `lumen-render`.
//!
//! Operates in display-referred working linear RGB right after the look
//! table (and output sharpen, if active) and right before grain + output
//! color space encoding. Mirrors `lumen-viewport`'s GPU halation pass.

use lumen_edit::Halation;
use rayon::prelude::*;

/// Working-space (Rec.2020) linear luminance weights.
pub const LUMA: [f32; 3] = [0.2627, 0.6780, 0.0593];

/// Scale applied to the blurred highlight excess before tinting.
pub const GAIN: f32 = 0.65;

/// Normalized 1D symmetric Gaussian weights for `0..=radius`.
pub fn gaussian_weights(sigma: f32) -> Vec<f32> {
    let sigma = sigma.max(0.5);
    let r = (sigma * 2.5).ceil().clamp(1.0, 64.0) as usize;
    let inv2s2 = -0.5 / (sigma * sigma);
    let mut w = Vec::with_capacity(r + 1);
    let mut sum = 1.0f32;
    w.push(1.0);
    for d in 1..=r {
        let v = (inv2s2 * (d * d) as f32).exp();
        w.push(v);
        sum += 2.0 * v;
    }
    let inv = 1.0 / sum;
    for v in &mut w {
        *v *= inv;
    }
    w
}

/// Highlight excess above `threshold` for one working-linear RGB pixel.
#[inline]
pub fn highlight_excess(rgb: [f32; 3], threshold: f32) -> f32 {
    let y = LUMA[0] * rgb[0] + LUMA[1] * rgb[1] + LUMA[2] * rgb[2];
    let span = (1.0 - threshold).max(1e-4);
    ((y - threshold) / span).clamp(0.0, 2.0)
}

/// Apply optical highlight halation in-place to a `w × h` display-linear
/// working RGB buffer. Does nothing when `halation.is_off()`.
pub fn apply_in_place(pixels: &mut [[f32; 3]], w: usize, h: usize, halation: Halation) {
    if halation.is_off() || w == 0 || h == 0 {
        return;
    }
    assert_eq!(pixels.len(), w * h);
    let amount = halation.effective_amount() * GAIN;
    let threshold = halation.threshold.clamp(0.0, 0.99);
    let sigma = halation.sigma_px(w.min(h) as f32);
    let weights = gaussian_weights(sigma);
    let r = weights.len() - 1;

    // 1. Fused highlight extraction + horizontal Gaussian pass: computes
    // highlight excess into a per-thread row buffer, avoiding a full-frame
    // `w * h * 4` allocation (244 MB on 61 MP) and an extra memory pass.
    let mut horiz = vec![0.0f32; w * h];
    horiz
        .par_chunks_mut(w)
        .zip(pixels.par_chunks(w))
        .for_each_init(
            || vec![0.0f32; w],
            |row_ex, (dst, src_px)| {
                for (e, &px) in row_ex.iter_mut().zip(src_px) {
                    *e = highlight_excess(px, threshold);
                }
                for x in 0..w {
                    let mut acc = weights[0] * row_ex[x];
                    for (d, &wt) in weights.iter().enumerate().skip(1) {
                        let xl = x.saturating_sub(d);
                        let xr = (x + d).min(w - 1);
                        acc += wt * (row_ex[xl] + row_ex[xr]);
                    }
                    dst[x] = acc;
                }
            },
        );

    // 3. Vertical Gaussian pass + additive red-orange emulsion scatter
    let tint = Halation::TINT;
    pixels.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, px) in row.iter_mut().enumerate() {
            let mut acc = weights[0] * horiz[y * w + x];
            for (d, &wt) in weights.iter().enumerate().skip(1) {
                let yt = y.saturating_sub(d);
                let yb = (y + d).min(h - 1);
                acc += wt * (horiz[yt * w + x] + horiz[yb * w + x]);
            }
            let glow = acc * amount;
            px[0] += glow * tint[0];
            px[1] += glow * tint[1];
            px[2] += glow * tint[2];
        }
    });
    let _ = r;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halation_scatters_warm_red_orange_glow_around_bright_highlight() {
        let (w, h) = (32, 32);
        let mut img = vec![[0.05f32; 3]; w * h];
        img[16 * w + 16] = [1.5, 1.5, 1.5];
        let hal = Halation {
            enabled: true,
            amount: 0.8,
            radius: 0.4,
            threshold: 0.8,
        };
        apply_in_place(&mut img, w, h, hal);
        // Neighboring dark pixel picks up red > green > blue glow.
        let n = img[16 * w + 17];
        assert!(n[0] > 0.05, "red channel should glow: {n:?}");
        assert!(
            n[0] > n[1] && n[1] > n[2],
            "glow should be red-orange: {n:?}"
        );
    }

    #[test]
    fn halation_off_leaves_pixels_unchanged() {
        let mut img = vec![[1.2f32, 1.0, 0.8]; 16];
        let before = img.clone();
        apply_in_place(&mut img, 4, 4, Halation::default());
        assert_eq!(img, before);
    }
}
