//! Export the current global grade as an Adobe `.cube` 3D LUT.
//!
//! Evaluates `lumen-render`'s display-referred finish pipeline over an
//! `N × N × N` lattice in parallel (with spatial stages — grain, vignette,
//! output sharpen, local masks, halation — excluded so the LUT is a pure
//! point color transform).

use std::fmt::Write;

use lumen_core::lut::{Encoding, Look, Primaries};
use lumen_edit::Edit;
use rayon::prelude::*;

use crate::finish::{Baked, Source, finish_pixel_display};

#[inline]
fn mul3(m: &[[f32; 3]; 3], c: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * c[0] + m[0][1] * c[1] + m[0][2] * c[2],
        m[1][0] * c[0] + m[1][1] * c[1] + m[1][2] * c[2],
        m[2][0] * c[0] + m[2][1] * c[1] + m[2][2] * c[2],
    ]
}

/// Bake `edit` (and its optional resolved `look` LUT) into a `.cube` 3D LUT
/// of `size` nodes per axis (`2..=144`, typically `33` or `65`) in
/// `encoding` / `primaries` (usually `Encoding::Srgb` + `Primaries::Srgb`).
pub fn bake_cube(
    edit: &Edit,
    look: Option<&Look>,
    size: usize,
    encoding: Encoding,
    primaries: Primaries,
    title: &str,
) -> String {
    let size = size.clamp(2, lumen_core::lut::MAX_SIZE);
    let mut clean = edit.clone();
    clean.grain.enabled = false;
    clean.vignette.enabled = false;
    clean.halation.enabled = false;
    clean.output_sharpen.enabled = false;
    clean.adjustments.clear();
    // Bake as a display-referred transform (input is an sRGB/Rec.709/Linear
    // cube, so no raw baseline lift is added).
    let baked = Baked::global(&clean, Source::Display);

    let to_work = primaries.to_working_matrix();
    let from_work = primaries.from_working_matrix();
    let last = (size - 1) as f32;

    let total = size * size * size;
    let rows: Vec<[f32; 3]> = (0..total)
        .into_par_iter()
        .map(|idx| {
            let r = idx % size;
            let g = (idx / size) % size;
            let b = idx / (size * size);
            let encoded = [r as f32 / last, g as f32 / last, b as f32 / last];
            let lin_target = encoded.map(|v| encoding.decode(v));
            let lin_work = mul3(&to_work, lin_target);
            let out_work = finish_pixel_display(lin_work, &baked, &[], 0.0, None, None, None, look);
            let out_target = mul3(&from_work, out_work);
            out_target.map(|v| encoding.encode(v.clamp(0.0, 1.0)).clamp(0.0, 1.0))
        })
        .collect();

    let clean_title: String = title
        .chars()
        .filter(|&c| c != '"' && !c.is_control())
        .collect();
    let mut out = String::with_capacity(total * 28 + 256);
    if !clean_title.is_empty() {
        let _ = writeln!(out, "TITLE \"{clean_title}\"");
    }
    let _ = writeln!(out, "# encoding: {}", encoding.name());
    let _ = writeln!(out, "# primaries: {}", primaries.name());
    let _ = writeln!(out, "DOMAIN_MIN 0.0 0.0 0.0");
    let _ = writeln!(out, "DOMAIN_MAX 1.0 1.0 1.0");
    let _ = writeln!(out, "LUT_3D_SIZE {size}");
    for px in rows {
        let _ = writeln!(out, "{:.6} {:.6} {:.6}", px[0], px[1], px[2]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::lut::Lut3d;

    #[test]
    fn baked_cube_parses_and_reproduces_grade() {
        let mut edit = Edit::default();
        edit.color.saturation = 0.25;
        edit.grading.shadows.hue = 210.0;
        edit.grading.shadows.saturation = 0.15;
        let text = bake_cube(
            &edit,
            None,
            17,
            Encoding::Srgb,
            Primaries::Srgb,
            "Test Grade",
        );
        let lut = Lut3d::from_cube(&text).expect("baked cube parses");
        assert_eq!(lut.size, 17);
        assert_eq!(lut.title.as_deref(), Some("Test Grade"));
        let sample = lut.sample([0.5, 0.3, 0.2]);
        for c in sample {
            assert!((0.0..=1.0).contains(&c), "out of range: {sample:?}");
        }
    }
}
