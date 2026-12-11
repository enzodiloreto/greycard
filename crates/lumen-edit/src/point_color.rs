//! Point color: a color picked from the picture, shifted in Oklab
//! where the picture is near it (§857). Finer than the mixer's
//! eight bands: one skin tone or one sky without its neighbors.

use serde::{Deserialize, Serialize};

/// How many picked points a frame may carry: the shader packs
/// eight, and more would mostly fight over the same pixels.
pub const MAX_POINTS: usize = 8;

/// One picked color and what is done to the pixels near it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointColor {
    /// Oklab hue of the picked center, degrees.
    pub hue: f32,
    /// Oklab chroma of the picked center.
    pub chroma: f32,
    /// Oklab lightness of the picked center.
    pub luma: f32,
    /// How far in hue the point reaches, degrees either way.
    pub hue_range: f32,
    /// How far in chroma.
    pub chroma_range: f32,
    /// How far in lightness.
    pub luma_range: f32,
    /// Hue shift applied at full weight, degrees.
    pub hue_shift: f32,
    /// Saturation shift at full weight, -1..1 (chroma × 1+w·s).
    pub saturation: f32,
    /// Luminance shift at full weight, stops (as the mixer's).
    pub luminance: f32,
}

impl Default for PointColor {
    fn default() -> Self {
        Self {
            hue: 0.0,
            chroma: 0.0,
            luma: 0.5,
            hue_range: 40.0,
            chroma_range: 0.12,
            luma_range: 0.35,
            hue_shift: 0.0,
            saturation: 0.0,
            luminance: 0.0,
        }
    }
}

impl PointColor {
    /// A point freshly picked at an Oklab center, shifts at rest.
    pub fn picked(hue: f32, chroma: f32, luma: f32) -> Self {
        Self {
            hue,
            chroma,
            luma,
            ..Self::default()
        }
    }

    /// Nothing moved: the point may as well not be there.
    pub fn is_identity(&self) -> bool {
        self.hue_shift == 0.0 && self.saturation == 0.0 && self.luminance == 0.0
    }

    /// How much of this point a pixel at the given Oklab reading
    /// takes: one smooth falloff per axis, times the mixer's
    /// confidence in the pixel's own hue (near-grey has none to
    /// speak of). The shader computes the same number.
    pub fn weight(&self, hue: f32, chroma: f32, luma: f32) -> f32 {
        falloff(hue_distance(hue, self.hue) / self.hue_range.max(1.0e-4))
            * falloff((chroma - self.chroma).abs() / self.chroma_range.max(1.0e-4))
            * falloff((luma - self.luma).abs() / self.luma_range.max(1.0e-4))
            * crate::mixer::confidence(chroma)
    }
}

/// Circular hue distance in degrees, 0..180.
pub fn hue_distance(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 { 360.0 - d } else { d }
}

/// 1 at the center, 0 at and past the range, smooth between:
/// `1 - smoothstep(t)`, the Hermite the shader's smoothstep
/// evaluates identically.
fn falloff(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// The points a frame actually carries: at most [`MAX_POINTS`].
pub fn effective(points: &[PointColor]) -> Vec<PointColor> {
    points.iter().take(MAX_POINTS).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_the_center_the_point_is_fully_there() {
        let p = PointColor::picked(30.0, 0.1, 0.5);
        // Chroma past the mixer's full-confidence reach.
        assert!((p.weight(30.0, 0.1, 0.5) - 1.0).abs() < 1.0e-6);
        // Halfway to each range's edge, half weight on that axis.
        assert!((p.weight(50.0, 0.1, 0.5) - 0.5).abs() < 1.0e-6);
        assert!((p.weight(30.0, 0.16, 0.5) - 0.5).abs() < 1.0e-6);
        assert!((p.weight(30.0, 0.1, 0.675) - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn past_every_range_the_point_is_gone() {
        let p = PointColor::picked(30.0, 0.1, 0.5);
        assert_eq!(p.weight(80.0, 0.1, 0.5), 0.0);
        assert_eq!(p.weight(30.0, 0.4, 0.5), 0.0);
        assert_eq!(p.weight(30.0, 0.1, 0.95), 0.0);
    }

    #[test]
    fn hue_wraps_and_grey_has_no_hue_to_take() {
        let p = PointColor::picked(350.0, 0.1, 0.5);
        assert!(p.weight(10.0, 0.1, 0.5) > 0.4);
        assert_eq!(hue_distance(350.0, 10.0), 20.0);
        assert_eq!(hue_distance(10.0, 350.0), 20.0);
        // At the center's own chroma the confidence is full; a
        // near-grey pixel is trusted with no hue at all.
        let grey = PointColor::picked(30.0, 0.0, 0.5);
        assert_eq!(grey.weight(30.0, 0.0, 0.5), 0.0);
    }

    #[test]
    fn effective_caps_at_max_points() {
        let many: Vec<PointColor> = (0..12)
            .map(|i| PointColor::picked(i as f32, 0.1, 0.5))
            .collect();
        assert_eq!(effective(&many).len(), MAX_POINTS);
        assert_eq!(effective(&many[..3]).len(), 3);
    }

    #[test]
    fn a_picked_point_rests_and_round_trips() {
        let p = PointColor::picked(210.0, 0.08, 0.62);
        assert!(p.is_identity());
        let mut q = p;
        q.hue_shift = 15.0;
        assert!(!q.is_identity());
        let text = serde_json::to_string(&p).unwrap();
        let back: PointColor = serde_json::from_str(&text).unwrap();
        assert_eq!(back, p);
    }
}
