//! Film emulation: per-pixel film exposure, development, printing (or
//! slide scanning), and scan output (§925). Plain data only — this
//! crate does not depend on `greycard-film`. Off by default and left
//! out of a sidecar at its default, so every sidecar and develop key
//! written before it is unchanged.

use serde::{Deserialize, Serialize};

/// The Exposure compensation slider's ends, in stops (EV).
pub const EXPOSURE_EV: (f32, f32) = (-4.0, 4.0);

/// How the enlarger and the scanner are evaluated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Path {
    /// Sum over the 81 spectral bands per pixel: the reference.
    Exact,
    /// Baked 33³ 3D tables over CMY density (ΔE ≤ 0.017 vs Exact).
    #[default]
    Table,
    /// Baked 3D tables with output matrix and compression folded into
    /// the scanner's table.
    Folded,
}

impl Path {
    pub fn as_str(self) -> &'static str {
        match self {
            Path::Exact => "exact",
            Path::Table => "table",
            Path::Folded => "folded",
        }
    }

    pub fn from_index(i: i32) -> Self {
        match i {
            0 => Path::Exact,
            2 => Path::Folded,
            _ => Path::Table,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            Path::Exact => 0,
            Path::Table => 1,
            Path::Folded => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Film {
    /// The section's switch: off by default.
    pub enabled: bool,
    /// Film stock profile id from the pack (e.g. `kodak_portra_400`);
    /// empty for none.
    pub film: String,
    /// Print paper profile id from the pack (e.g. `kodak_endura_premier`);
    /// unused when `scan_film` is true.
    pub paper: String,
    /// Scan the film directly (slide workflow), ignoring `paper`.
    pub scan_film: bool,
    /// Camera exposure compensation in stops (EV), held to
    /// [`EXPOSURE_EV`] when applied.
    pub exposure_ev: f32,
    /// Evaluation path: exact spectral sum, 3D table, or folded table.
    pub path: Path,
}

impl Default for Film {
    fn default() -> Self {
        Self {
            enabled: false,
            film: String::new(),
            paper: String::new(),
            scan_film: false,
            exposure_ev: 0.0,
            path: Path::Table,
        }
    }
}

impl Film {
    /// Whether this is the default, which a sidecar leaves out.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the film stage does nothing: switched off, no film
    /// selected, or printing with no paper selected.
    pub fn is_off(&self) -> bool {
        !self.enabled || self.film.is_empty() || (!self.scan_film && self.paper.is_empty())
    }

    /// `exposure_ev` held to [`EXPOSURE_EV`], or `0.0` when not finite.
    pub fn clamped_exposure_ev(&self) -> f32 {
        if self.exposure_ev.is_finite() {
            self.exposure_ev.clamp(EXPOSURE_EV.0, EXPOSURE_EV.1)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_without_stock() {
        let mut f = Film::default();
        assert!(f.is_default() && f.is_off());
        f.enabled = true;
        assert!(f.is_off(), "no film id");
        f.film = "kodak_portra_400".into();
        assert!(f.is_off(), "printing without paper");
        f.scan_film = true;
        assert!(!f.is_off(), "scanning needs no paper");
        f.scan_film = false;
        f.paper = "kodak_endura_premier".into();
        assert!(!f.is_off());
        f.enabled = false;
        assert!(f.is_off());
    }

    #[test]
    fn exposure_ev_is_clamped_and_handles_non_finite() {
        let f = Film {
            exposure_ev: 10.0,
            ..Default::default()
        };
        assert_eq!(f.clamped_exposure_ev(), EXPOSURE_EV.1);
        let f = Film {
            exposure_ev: -10.0,
            ..Default::default()
        };
        assert_eq!(f.clamped_exposure_ev(), EXPOSURE_EV.0);
        let f = Film {
            exposure_ev: f32::NAN,
            ..Default::default()
        };
        assert_eq!(f.clamped_exposure_ev(), 0.0);
    }

    #[test]
    fn it_round_trips_and_an_empty_one_is_the_default() {
        let f = Film {
            enabled: true,
            film: "kodak_portra_400".into(),
            paper: "kodak_endura_premier".into(),
            scan_film: false,
            exposure_ev: 0.75,
            path: Path::Exact,
        };
        let json = serde_json::to_string(&f).unwrap();
        assert!(json.contains("\"exact\""), "{json}");
        assert_eq!(serde_json::from_str::<Film>(&json).unwrap(), f);
        assert_eq!(serde_json::from_str::<Film>("{}").unwrap(), Film::default());
    }
}
