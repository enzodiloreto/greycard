//! Optical highlight halation: red-orange emulsion scatter around bright
//! highlights (recreating the anti-halation-free glow of cinema stocks such
//! as Vision3 / CineStill 800T).
//!
//! Applied in display-referred linear space before the final output encoding,
//! mirrored identically between `lumen-render` (CPU export) and
//! `lumen-viewport` (GPU shader).

use serde::{Deserialize, Serialize};

/// Optical highlight halation parameters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Halation {
    pub enabled: bool,
    /// Strength of the red-orange highlight scatter (0.0 = off, 1.0 = strong).
    pub amount: f32,
    /// Relative scatter radius as a fraction of the short image edge
    /// (0.0 = tight ~0.25%, 1.0 = wide ~2.5%).
    pub radius: f32,
    /// Display-linear luminance threshold above which highlights begin to
    /// scatter into the emulsion (default 0.80).
    pub threshold: f32,
}

impl Default for Halation {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.0,
            radius: 0.35,
            threshold: 0.80,
        }
    }
}

impl Halation {
    /// Whether halation would visibly change any pixel.
    pub fn is_off(&self) -> bool {
        !self.enabled || self.amount <= 0.0
    }

    /// Clamped strength in `[0, 1]`, or `0.0` when disabled.
    pub fn effective_amount(&self) -> f32 {
        if self.enabled {
            self.amount.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Scatter tint in working linear RGB (deep red-orange film base reflection).
    pub const TINT: [f32; 3] = [1.0, 0.16, 0.02];

    /// Radius in pixels for an image whose short side is `short_side`.
    pub fn sigma_px(&self, short_side: f32) -> f32 {
        let frac = 0.0025 + self.radius.clamp(0.0, 1.0) * 0.0225;
        (short_side * frac).clamp(1.0, 48.0)
    }
}
