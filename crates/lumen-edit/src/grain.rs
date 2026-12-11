//! Film grain: a noise over the frame as shown, in the frame's own
//! units so a size looks the same at any size of export, laid on the
//! finished picture as luminance, weighted towards the midtones and
//! upper midtones, as a scanned negative shows it. Value noise on a
//! lattice from an integer hash, so the shader and the export draw
//! the same grain to the bit of the hash.

use serde::{Deserialize, Serialize};

/// The crystal's shape, as film has it: cubic grains are the classic
/// ones, coarse and clumpy; tabular ones are flat, finer and more
/// even for their size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Cubic,
    Tabular,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Cubic, Kind::Tabular];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Cubic => "Cubic",
            Kind::Tabular => "Tabular",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    /// What a kind's field is like. The shader's `grain_at` has
    /// these too, packed by [`Grain::params`].
    pub fn character(self) -> Character {
        match self {
            // Coarser, heavier low octaves, dyes more alike.
            Kind::Cubic => Character {
                weights: [0.55, 0.85, 1.0, 0.55, 0.25],
                rho: 0.45,
                norm: 1.0,
            },
            // Finer, heavier high octaves, dyes more apart.
            Kind::Tabular => Character {
                weights: [0.9, 0.85, 0.7, 0.45, 0.2],
                rho: 0.25,
                norm: 1.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grain {
    /// The section's switch.
    pub enabled: bool,
    /// How much, 0 to [`AMOUNT_MAX`]: 1 is the full grain the section
    /// has always had, 2 twice it.
    pub amount: f32,
    /// The grain's cell, thousandths of the frame's width.
    pub size: f32,
    /// How even the grain is, 0 to 1 (the panel shows 0 to 100). At
    /// [`ROUGHNESS`], the default, the grain as it has always been; under
    /// it the crystals grow alike in size and strength, an even sheen;
    /// over it they gather in clumps and larger ones join them
    /// ([`Grain::rough`]). Left out of a state at its default, so a state
    /// from before it reads, writes, and is keyed as it was.
    #[serde(skip_serializing_if = "at_default_roughness")]
    pub roughness: f32,
    #[serde(deserialize_with = "crate::meta::newer_loose")]
    pub kind: Kind,
}

/// The Amount's ceiling: twice the full grain of the first builds,
/// whose 0 to 1 it continues on the same law.
pub const AMOUNT_MAX: f32 = 2.0;

/// The default Roughness: the grain as it was before it had one.
pub const ROUGHNESS: f32 = 0.5;

fn at_default_roughness(r: &f32) -> bool {
    *r == ROUGHNESS
}

impl Default for Grain {
    fn default() -> Self {
        Self {
            enabled: true,
            amount: 0.0,
            size: 0.5,
            roughness: ROUGHNESS,
            kind: Kind::Cubic,
        }
    }
}

/// A mask's Grain: an Amount in the picture's own units, -1 to 1 (the
/// panel shows ±100), added to the picture's Amount under the mask's
/// weight. -1 takes away 100% of the picture's grain: all of it up to
/// 100%, half of it at 200%; +1 adds a full 100% on top of it; with the picture's at 0% (or
/// its switch off), +0.5 grains at 50% inside the mask alone. Always at
/// the picture's Size and kind, and one field over the frame: the mask
/// changes how strong it is, and never draws a second one. Read only on
/// a mask's look. Left out of a sidecar at its default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalGrain {
    /// The section's switch: off, the share stays set and does nothing.
    pub enabled: bool,
    /// The share, -1 to 1.
    pub amount: f32,
}

impl Default for LocalGrain {
    fn default() -> Self {
        Self {
            enabled: true,
            amount: 0.0,
        }
    }
}

impl LocalGrain {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The share that acts: none while the switch is off, held to the
    /// slider's ends.
    pub fn acting(&self) -> f32 {
        if self.enabled {
            self.amount.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

impl Grain {
    /// The picture's own Amount as it acts, 0 to [`AMOUNT_MAX`]: none
    /// while its switch is off.
    pub fn acting(&self) -> f32 {
        if self.enabled {
            self.amount.clamp(0.0, AMOUNT_MAX)
        } else {
            0.0
        }
    }

    /// The grain the frame's one field is drawn at, and the picture's
    /// acting Amount `a` ([`Self::acting`]), which [`scale`] reads: the
    /// picture's grain where `a` is over zero; otherwise, where a mask
    /// adds some (`masks_add`, as the render crate's
    /// `finish::grain_drawn` finds), the picture's Size and kind at a
    /// full Amount; none where nothing can grain.
    pub fn drawn(&self, masks_add: bool) -> Option<(Grain, f32)> {
        let a = self.acting();
        if a > 0.0 {
            Some((*self, a))
        } else if masks_add {
            Some((
                Grain {
                    enabled: true,
                    amount: 1.0,
                    ..*self
                },
                0.0,
            ))
        } else {
            None
        }
    }
}

/// A pixel's strength of the drawn grain ([`Grain::drawn`]), as a
/// factor on it: the amount there is `max(a + k, 0)`, with `a` the
/// picture's acting Amount and `k` the masks' Amounts summed by their
/// weights, held to -1 to 1. The field is drawn at `a` where that is
/// over zero, so the factor is `max(a + k, 0) / a`, and exactly 1 at
/// `k` of zero, the picture as it was to the bit; at a full Amount
/// otherwise, so the factor is `max(k, 0)`. Continuous in `a` and `k`
/// both: as `a` falls to zero the grain is `a + k` of a full field
/// either way. The shader's `grain_share` is this.
#[inline]
pub fn scale(a: f32, k: f32) -> f32 {
    let k = k.clamp(-1.0, 1.0);
    if a > 0.0 {
        if k == 0.0 { 1.0 } else { (a + k).max(0.0) / a }
    } else {
        k.max(0.0)
    }
}

/// What a full amount adds at the weighting's peak (`GRAIN_PEAK`) to
/// an encoded value; the shadows and highlights keep a little over
/// half of that. Unchanged since the shadow-weighted curve, so an
/// edit's `Amount` still means about what it did in the midtones.
pub const GRAIN_SCALE: f32 = 0.12;

/// Where the tonal weighting peaks: a touch above mid grey, where a
/// face or a bright sky sits.
const GRAIN_PEAK: f32 = 0.6;

/// The peak's height, a fraction of `GRAIN_SCALE`: close to what the
/// old shadow-weighted curve gave at mid grey, so an edit's `Amount`
/// reads about the same there even though the curve's shape has
/// moved.
const GRAIN_PEAK_WEIGHT: f32 = 0.8;

/// The floor at the shadow and highlight ends, a fraction of the
/// peak: a scanned film's grain falls to 20 to 40% of its midtone
/// strength at the ends (the 2026-11-29 flat-field measurements,
/// §856), so the floor sits at 30% — a sky or a bright face still
/// shows grain, and deep shadow keeps some too, without the ends
/// carrying half the midtones' weight (§861).
const GRAIN_FLOOR: f32 = 0.30;

/// A hash of a lattice point and a seed to 32 bits. The shader's
/// `grain_hash` is this, so the two must change together.
pub fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h =
        x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h
}

/// The finest lattice's pitch, thousandths of the frame's width: the
/// smallest size, where every crystal has its home.
pub const BASE: f32 = 0.1;

impl Grain {
    pub fn is_off(&self) -> bool {
        !self.enabled || self.amount <= 0.0
    }

    /// What the field is made of, as both draws take it: the five
    /// octaves' weights after the Roughness tilts them, the
    /// channels' shared fraction, the scale, and how far the field
    /// gathers into clumps.
    ///
    /// Under the default Roughness the spectrum tilts fine-wards:
    /// each finer octave's weight grows by `2.0`, compounded from
    /// the coarsest up, raised to how far under it is — an even,
    /// fine texture, no coarse clouds for the grain to lie unevenly
    /// in. Over it the field gathers: a slow lattice read across
    /// the frame makes it stronger in its thick places and fainter
    /// between, at the same energy (its mean square is
    /// [`CLUMP_MEAN_SQUARE`], so the scale answers for it). At the
    /// default, neither runs.
    fn parts(&self) -> ([f32; 5], f32, f32, f32) {
        let c = self.kind.character();
        let mut w = c.weights;
        let mut norm = c.norm;
        let d = (self.roughness.clamp(0.0, 1.0) - ROUGHNESS) * 2.0;
        if d < 0.0 {
            let step = 2.0f32.powf(-d);
            w = [
                w[0] * step.powi(4),
                w[1] * step.powi(3),
                w[2] * step * step,
                w[3] * step,
                w[4],
            ];
        }
        if d > 0.0 {
            norm /= (1.0 + (CLUMP_MOD * d).powi(2) * CLUMP_MEAN_SQUARE).sqrt();
        }
        (w, c.rho, norm, d.max(0.0))
    }

    /// The field's packing for the shader's `grain0`..`grain3`: the
    /// Amount held to its ends, the size in thousandths, the
    /// channels' shared fraction and the scale; the octaves'
    /// weights; how far the field gathers. The Amount here is the
    /// grain's own; a drawn amount the masks set is laid over it
    /// by the caller.
    pub fn params(&self) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
        let (w, rho, norm, clump) = self.parts();
        (
            [
                self.amount.clamp(0.0, AMOUNT_MAX),
                self.size.max(BASE),
                rho,
                norm,
            ],
            [w[0], w[1], w[2], w[3]],
            [w[4], clump, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
        )
    }

    /// The grain at (u, v), fractions of a frame `aspect` (width over
    /// height) wide, per channel, about -amount to amount: a
    /// multi-octave field at the size's scale, one common part the
    /// channels share and one each their own, so the dyes are only
    /// partly correlated as a scanned negative's are. The shader's
    /// `grain_at` is this. A point sample: no footprint.
    pub fn at(&self, u: f32, v: f32, aspect: f32) -> [f32; 3] {
        self.at_footprint(u, v, aspect, 0.0)
    }

    /// As [`Self::at`], averaged over a pixel `footprint` thousandths
    /// of the frame's width wide: each octave is damped as a
    /// Gaussian of its cell stirred into a square pixel is — the
    /// pixel's box adds its width squared over twelve to the
    /// octave's variance — so below 1:1 the grain melts the way the
    /// picture does instead of turning to pixel noise. The scale
    /// holds at no footprint, so the finer octaves' loss is the
    /// whole of it.
    pub fn at_footprint(&self, u: f32, v: f32, aspect: f32, footprint: f32) -> [f32; 3] {
        let (w, rho, norm, clump) = self.parts();
        let size = self.size.max(BASE);
        let (x0, y0) = (u * 1000.0, v * 1000.0 / aspect);
        let p2 = footprint * footprint / 12.0;
        let mut att = [0.0f32; 5];
        let mut sw = 0.0f32;
        for k in 0..5 {
            let s = size * OCTAVE_SIGMAS[k];
            att[k] = w[k] * (s * s / (s * s + p2));
            sw += w[k] * w[k];
        }
        let renorm = if sw > 0.0 { 1.0 / sw.sqrt() } else { 0.0 };
        let mut common = 0.0f32;
        for k in 0..5 {
            let s = size * OCTAVE_SIGMAS[k];
            common += att[k] * lattice(x0 / s + 64.0, y0 / s + 64.0, COMMON_SEED + k as u32);
        }
        let (shared, own_scale) = (rho.sqrt(), (1.0 - rho).sqrt());
        let mut out = [0.0f32; 3];
        for (ch, o) in out.iter_mut().enumerate() {
            let mut own = 0.0f32;
            for k in 0..5 {
                let s = size * OCTAVE_SIGMAS[k];
                own += att[k]
                    * lattice(
                        x0 / s + 64.0,
                        y0 / s + 64.0,
                        OWN_SEED + ch as u32 * 16 + k as u32,
                    );
            }
            *o = (shared * common + own_scale * own) * renorm;
        }
        if clump > 0.0 {
            let g = lattice(
                x0 / (CLUMP_CELLS * size) + 64.0,
                y0 / (CLUMP_CELLS * size) + 64.0,
                CLUMP_SEED,
            );
            let m = 1.0 + CLUMP_MOD * clump * g;
            out = out.map(|s| s * m);
        }
        let a = self.amount.clamp(0.0, AMOUNT_MAX) * norm;
        out.map(|s| a * s)
    }
}

/// The octaves' cells, in cells of the size: a quarter of it to
/// four times it, so the texture has smaller and larger structure
/// than the Size alone says, as a scanned negative's does.
const OCTAVE_SIGMAS: [f32; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];

/// How much stronger the field is in the thick of a cluster, and
/// how much fainter between, at full Roughness over its default.
const CLUMP_MOD: f32 = 0.75;

/// The clusters' lattice, in cells of the size.
const CLUMP_CELLS: f32 = 8.0;

/// The mean square of a lattice value noise: its lattice values even
/// over -1 to 1 (a third), times a smoothstep blend's mean of
/// `s² + (1 - s)²`, 26/35, in each direction.
const CLUMP_MEAN_SQUARE: f32 = (26.0 / 35.0) * (26.0 / 35.0) / 3.0;

/// The seed of the clumps' lattice, apart from every other hash's.
const CLUMP_SEED: u32 = 0x200;

/// The seeds of the field's lattices, apart from every other hash's:
/// the part all three channels share, and each channel's own.
const COMMON_SEED: u32 = 0x400;
const OWN_SEED: u32 = 0x500;

/// Value noise, -1 to 1: a hash at each corner of the lattice cell
/// holding (x, y) in cells of the lattice, blended by a smoothstep.
/// The shader's `grain_lattice` is this.
#[inline]
fn lattice(x: f32, y: f32, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (i, j) = (fx as u32, fy as u32);
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let h = |i: u32, j: u32| (hash(i, j, seed) >> 8) as f32 / 16_777_215.0 * 2.0 - 1.0;
    let top = h(i, j) + (h(i + 1, j) - h(i, j)) * sx;
    let bottom = h(i, j + 1) + (h(i + 1, j + 1) - h(i, j + 1)) * sx;
    top + (bottom - top) * sy
}

impl Grain {
    /// The grain's weight at an encoded luma: peaks at `GRAIN_PEAK`,
    /// in the midtones and upper midtones, and eases off towards both
    /// ends, to `GRAIN_FLOOR` of its peak there (§861). The shader's
    /// `grain_apply` has this same curve.
    ///
    /// A scanned negative is why: perceived grain is noise in density,
    /// and density is close to linear in log exposure only through the
    /// film's straight line, so encoded value (which bends that
    /// straight line towards black and white through the toe and
    /// shoulder) carries the most of that noise where the curve's
    /// slope is highest — the midtones and a stop or so over them,
    /// where a face or a clear sky sits — and less at either end: the
    /// toe, close to the film's base with little density left to vary,
    /// and the shoulder, compressing towards white. Grain never
    /// vanishes at either end, the way a print does not.
    fn weight(luma: f32) -> f32 {
        let l = luma.clamp(0.0, 1.0);
        // luma/peak to the 1.5, as `r * r.sqrt()` rather than `powf`:
        // the shader's `sqrt` is precise the way its general `pow` is
        // not, and the two must land on the same bit, pixel for pixel.
        let r = l / GRAIN_PEAK;
        let bump = r * r.sqrt() * ((1.0 - l) / (1.0 - GRAIN_PEAK));
        GRAIN_SCALE * GRAIN_PEAK_WEIGHT * (GRAIN_FLOOR + (1.0 - GRAIN_FLOOR) * bump)
    }

    /// An encoded output value with its grain: `noise` from `at`,
    /// scaled by `weight`'s tonal curve and cut per channel in the
    /// virtual negative's coverage.
    ///
    /// The cut (§861): the noise is a fluctuation of dye coverage,
    /// and coverage that saturates towards either rail has less dye
    /// left to vary — `4c(1−c)`, with `c = 1 − e` the coverage the
    /// encoded value implies, is that variance's shape. It is cut
    /// to never under 65% (`0.65 + 0.35·4c(1−c)`), so the ends keep
    /// grain, and it is exactly 1 at mid-grey. It only scales
    /// zero-mean noise, so it cannot move the level itself; near a
    /// rail the smaller centred swing is also clipped less by the
    /// final clamp, so the mean holds there instead of sagging
    /// inwards. The shader's `grain_apply` cuts the same way.
    pub fn apply(noise: [f32; 3], e: [f32; 3]) -> [f32; 3] {
        let luma = 0.2126 * e[0] + 0.7152 * e[1] + 0.0722 * e[2];
        let w = Self::weight(luma);
        let cut = |v: f32| {
            let c = 1.0 - v.clamp(0.0, 1.0);
            0.65 + 0.35 * (4.0 * c * (1.0 - c))
        };
        [
            (e[0] + noise[0] * w * cut(e[0])).clamp(0.0, 1.0),
            (e[1] + noise[1] * w * cut(e[1])).clamp(0.0, 1.0),
            (e[2] + noise[2] * w * cut(e[2])).clamp(0.0, 1.0),
        ]
    }
}
/// What one flat patch of a scan measures: its level, and how much
/// it varies at that level. The unit of the grain calibration
/// harness (§871): measure clipped patches of one neutral step
/// wedge (or bracketed grey cards) at a fixed pitch, and
/// [`calibrate`] reads the tone law and the ends' floor off them,
/// against the law [`Grain::weight`] and the coverage cut now use —
/// both of which §861 left chosen inside a measured band rather
/// than measured on the user's film and scanner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatchStats {
    /// The patch's encoded luma (Rec. 709), the mean over its pixels.
    pub level: f32,
    /// The standard deviation of each channel about its own mean:
    /// the grain's spread at that level, with the scanner's noise
    /// (and any texture in the wedge itself) still in it.
    pub sigma: [f32; 3],
    /// The raw kurtosis of the luma deviations: 3 for a Gaussian,
    /// under for a bounded field, over for a spiky one. A film's
    /// grain is one or the other; the field's lattice, a value
    /// noise, is under (§856 holds it there).
    pub kurtosis: f32,
    /// The mean correlation between the channels' deviations: 1
    /// would be luma alone, 0 three independent noises. A scan's
    /// dyes sit between, and the field's shared fraction would be
    /// set from this number.
    pub channels: f32,
}

impl PatchStats {
    /// The channels' spread averaged: the one number the tone law
    /// is read from.
    pub fn spread(&self) -> f32 {
        (self.sigma[0] + self.sigma[1] + self.sigma[2]) / 3.0
    }
}

/// Measure one flat patch of encoded pixels `0..1`. An empty patch
/// measures nothing: level and spread 0, kurtosis 0.
pub fn measure_patch(pixels: &[[f32; 3]]) -> PatchStats {
    let n = pixels.len() as f32;
    if n == 0.0 {
        return PatchStats {
            level: 0.0,
            sigma: [0.0; 3],
            kurtosis: 0.0,
            channels: 0.0,
        };
    }
    let mut mean = [0.0f32; 3];
    for p in pixels {
        for k in 0..3 {
            mean[k] += p[k];
        }
    }
    mean = mean.map(|m| m / n);
    let level = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
    let mut var = [0.0f32; 3];
    let mut cov = [[0.0f32; 3]; 3];
    let (mut m2, mut m4) = (0.0f32, 0.0f32);
    for p in pixels {
        let d = [p[0] - mean[0], p[1] - mean[1], p[2] - mean[2]];
        for a in 0..3 {
            var[a] += d[a] * d[a];
            for b in 0..3 {
                cov[a][b] += d[a] * d[b];
            }
        }
        let l = 0.2126 * d[0] + 0.7152 * d[1] + 0.0722 * d[2];
        m2 += l * l;
        m4 += l * l * l * l;
    }
    let sigma = var.map(|v| (v / n).sqrt());
    let kurtosis = if m2 > 0.0 {
        (m4 / n) / ((m2 / n) * (m2 / n))
    } else {
        0.0
    };
    let mut channels = 0.0f32;
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        if sigma[a] > 0.0 && sigma[b] > 0.0 {
            channels += (cov[a][b] / n) / (sigma[a] * sigma[b]);
        }
    }
    PatchStats {
        level,
        sigma,
        kurtosis,
        channels: channels / 3.0,
    }
}

/// The tone law as a spread: [`Grain::weight`] with the coverage
/// cut of [`Grain::apply`] at a neutral level, the shape a flat
/// patch's spread follows if the law is the film's.
fn law_shape(luma: f32) -> f32 {
    let l = luma.clamp(0.0, 1.0);
    let c = 1.0 - l;
    Grain::weight(l) * (0.65 + 0.35 * (4.0 * c * (1.0 - c)))
}

/// One patch read against the law: its measured spread, that
/// spread and the law each taken against their peak, and their
/// ratio — 1 where the film and the law agree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalRow {
    pub level: f32,
    pub measured: f32,
    pub shape: f32,
    pub law: f32,
    pub ratio: f32,
}

/// What a set of measured patches says: the level of the most
/// grain, the floor the ends imply, and every patch's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    /// The suggested `GRAIN_FLOOR`: the law's floor rescaled by
    /// what the end patches (level at most 0.1 or at least 0.9)
    /// measure against it. The current floor when no end patch
    /// was measured, or nothing spread at all.
    pub floor: f32,
    /// The level whose patch spread most, scanner noise removed.
    pub peak: f32,
    pub rows: Vec<CalRow>,
}

/// Read the tone law off measured patches (§871).
///
/// `scanner` is the spread of the scanner alone — a blank or
/// re-scanned flat field measured the same way — subtracted in
/// quadrature from every patch, as independent noises add. The
/// patches are assumed neutral (one level, three channels alike),
/// at one pitch, with the film's own grain the only spread left
/// after that subtraction: a wedge with texture of its own, or
/// patches at mixed sizes, read as grain that is not there.
///
/// The peak is the level that spread most. Each patch's shape is
/// its corrected spread over the peak's, its law the same ratio
/// for [`law_shape`]; a ratio under 1 says the film falls off
/// faster than the law there. The floor suggestion is the law's
/// `GRAIN_FLOOR` scaled by the mean ratio of the end patches.
pub fn calibrate(patches: &[PatchStats], scanner: f32) -> Calibration {
    let measured: Vec<f32> = patches
        .iter()
        .map(|p| {
            let s = p.spread();
            (s * s - scanner * scanner).max(0.0).sqrt()
        })
        .collect();
    let (mut peak_at, mut peak_spread) = (usize::MAX, 0.0f32);
    for (i, &m) in measured.iter().enumerate() {
        if m > peak_spread {
            peak_spread = m;
            peak_at = i;
        }
    }
    let peak = if peak_at == usize::MAX {
        GRAIN_PEAK
    } else {
        patches[peak_at].level
    };
    let law_peak = law_shape(peak);
    let mut rows = Vec::with_capacity(patches.len());
    let (mut ratio_sum, mut ratio_n) = (0.0f32, 0u32);
    for (p, &m) in patches.iter().zip(&measured) {
        let shape = if peak_spread > 0.0 {
            m / peak_spread
        } else {
            0.0
        };
        let law = if law_peak > 0.0 {
            law_shape(p.level) / law_peak
        } else {
            0.0
        };
        let ratio = if law > 0.0 { shape / law } else { 0.0 };
        if (p.level <= 0.1 || p.level >= 0.9) && law > 0.0 {
            ratio_sum += ratio;
            ratio_n += 1;
        }
        rows.push(CalRow {
            level: p.level,
            measured: m,
            shape,
            law,
            ratio,
        });
    }
    let floor = if peak_spread > 0.0 && ratio_n > 0 {
        (GRAIN_FLOOR * ratio_sum / ratio_n as f32).clamp(0.02, 0.9)
    } else {
        GRAIN_FLOOR
    };
    Calibration { floor, peak, rows }
}

/// What a kind's field is like: its octaves' weights (five, from a
/// quarter of the size's cell to four times it), how much of the
/// field the three channels share (the rest is each channel's own,
/// so the dyes are only partly correlated), and the scale that
/// brings the sum to about the amount.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Character {
    pub weights: [f32; 5],
    pub rho: f32,
    pub norm: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mask's Amount adds to the picture's: the factor on the drawn
    /// field is one at none to the bit, nothing where the sum is under
    /// zero, the sum over the picture's where it grains and the masks'
    /// alone where it does not, held at the ends; and continuous as the
    /// picture's Amount falls through zero. The field is drawn at the
    /// picture's settings, at a full Amount where only the masks grain.
    #[test]
    fn a_masks_amount_adds_to_the_pictures() {
        assert_eq!(scale(0.4, 0.0), 1.0);
        assert_eq!(scale(0.7, -1.0), 0.0);
        assert_eq!(scale(0.4, 0.4), 2.0);
        assert_eq!(scale(0.4, -0.2), 0.5);
        assert_eq!(scale(0.4, 3.0), (0.4f32 + 1.0) / 0.4);
        assert_eq!(scale(0.0, 0.0), 0.0);
        assert_eq!(scale(0.0, -1.0), 0.0);
        assert_eq!(scale(0.0, 0.5), 0.5);
        assert_eq!(scale(0.0, 2.0), 1.0);
        // The amount laid on, a * factor (or the factor alone at a full
        // field), through a = 0 at a fixed k.
        let laid = |a: f32, k: f32| {
            if a > 0.0 {
                a * scale(a, k)
            } else {
                scale(a, k)
            }
        };
        for k in [-0.3f32, 0.0, 0.25, 1.0] {
            let mut last = laid(0.0, k);
            for i in 1..=200 {
                let a = i as f32 * 0.0005;
                let now = laid(a, k);
                assert!((now - last).abs() < 0.001, "k {k}, a {a}: {last} to {now}");
                assert!((now - (a + k).max(0.0)).abs() < 1e-6, "k {k}, a {a}");
                last = now;
            }
        }
        let picture = Grain {
            amount: 0.3,
            size: 1.2,
            kind: Kind::Tabular,
            ..Grain::default()
        };
        assert_eq!(picture.drawn(false), Some((picture, 0.3)));
        assert_eq!(picture.drawn(true), Some((picture, 0.3)));
        for off in [
            Grain {
                amount: 0.0,
                ..picture
            },
            Grain {
                enabled: false,
                ..picture
            },
        ] {
            assert_eq!(off.drawn(false), None);
            let (drawn, base) = off.drawn(true).unwrap();
            assert_eq!(base, 0.0);
            assert!(drawn.enabled && drawn.amount == 1.0);
            assert_eq!((drawn.size, drawn.kind), (1.2, Kind::Tabular));
        }
        let local = LocalGrain {
            enabled: false,
            amount: 0.5,
        };
        assert_eq!(local.acting(), 0.0);
        assert_eq!(
            LocalGrain {
                amount: 3.0,
                ..LocalGrain::default()
            }
            .acting(),
            1.0
        );
        assert!(LocalGrain::default().is_default());
    }

    /// Twice the Amount is twice the grain, exactly, at every
    /// Roughness and size, and the Amount is held at twice the
    /// full grain.
    #[test]
    fn twice_the_amount_is_twice_the_grain() {
        for kind in Kind::ALL {
            for size in [0.1f32, 0.17, 0.5, 0.8, 1.3, 2.0] {
                let base = Grain {
                    amount: 1.0,
                    size,
                    kind,
                    ..Grain::default()
                };
                for roughness in [0.0f32, 0.5, 1.0] {
                    let two = Grain {
                        amount: 2.0,
                        roughness,
                        ..base
                    };
                    let one = Grain { roughness, ..base };
                    for i in 0..100 {
                        let (u, v) = (0.0011 * i as f32, 0.2);
                        assert_eq!(two.at(u, v, 1.5), one.at(u, v, 1.5).map(|n| 2.0 * n));
                    }
                }
                assert_eq!(
                    Grain {
                        amount: 5.0,
                        ..base
                    }
                    .at(0.2, 0.3, 1.5),
                    Grain {
                        amount: 2.0,
                        ..base
                    }
                    .at(0.2, 0.3, 1.5)
                );
            }
        }
        assert_eq!(
            Grain {
                amount: 3.0,
                ..Grain::default()
            }
            .acting(),
            AMOUNT_MAX
        );
    }

    /// The root mean square of the green channel over a patch `n`
    /// samples a side, a quarter of a cell of the size apart; the spread
    /// of its blocks' own (eight by eight samples, two cells) over their
    /// mean, how unevenly the grain lies; and its kurtosis, how far a few
    /// strong crystals stand out of the rest.
    fn energy(g: &Grain, n: usize) -> (f32, f32, f32) {
        let step = g.size / 1000.0 / 4.0;
        let mut field = vec![0.0f32; n * n];
        for j in 0..n {
            for i in 0..n {
                field[j * n + i] = g.at(0.1 + i as f32 * step, 0.2 + j as f32 * step, 1.5)[1];
            }
        }
        let count = (n * n) as f64;
        let ms = field.iter().map(|x| (x * x) as f64).sum::<f64>() / count;
        let fourth = field.iter().map(|x| (x * x * x * x) as f64).sum::<f64>() / count;
        let b = 8;
        let blocks: Vec<f64> = (0..n / b)
            .flat_map(|bj| (0..n / b).map(move |bi| (bi, bj)))
            .map(|(bi, bj)| {
                let mut s = 0.0f64;
                for j in 0..b {
                    for i in 0..b {
                        let x = field[(bj * b + j) * n + bi * b + i] as f64;
                        s += x * x;
                    }
                }
                (s / (b * b) as f64).sqrt()
            })
            .collect();
        let mean = blocks.iter().sum::<f64>() / blocks.len() as f64;
        let spread = (blocks.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>()
            / blocks.len() as f64)
            .sqrt();
        (
            ms.sqrt() as f32,
            (spread / mean) as f32,
            (fourth / (ms * ms)) as f32,
        )
    }

    /// Across the Roughness the grain's energy holds, so the Amount
    /// means one amount, for both kinds at small, middle, and large
    /// sizes; under the default the crystals are alike (a lower
    /// kurtosis, no few strong ones standing out), and over it the grain
    /// lies more and more unevenly.
    #[test]
    fn roughness_keeps_the_energy_and_moves_the_evenness() {
        for kind in Kind::ALL {
            for size in [0.2f32, 0.5, 1.6] {
                let at = |roughness: f32| {
                    energy(
                        &Grain {
                            amount: 1.0,
                            size,
                            roughness,
                            kind,
                            ..Grain::default()
                        },
                        400,
                    )
                };
                let (rms0, uneven0, kurt0) = at(ROUGHNESS);
                let mut last_uneven = 0.0;
                for r in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                    let (rms, uneven, kurt) = at(r);
                    eprintln!(
                        "{kind:?} size {size} roughness {r}: rms {rms:.4} ({:.3}), \
                         uneven {uneven:.3}, kurtosis {kurt:.2}",
                        rms / rms0
                    );
                    assert!(
                        (rms / rms0 - 1.0).abs() < 0.08,
                        "{kind:?} {size} {r}: {rms} {rms0}"
                    );
                    if r >= ROUGHNESS {
                        assert!(uneven > last_uneven, "{kind:?} {size} {r}");
                        last_uneven = uneven;
                    }
                }
                let (_, rough, _) = at(1.0);
                assert!(rough > uneven0 * 1.5, "{kind:?} {size}: {rough} {uneven0}");
                let (_, smooth, _) = at(0.0);
                if kind == Kind::Cubic {
                    assert!(
                        smooth < uneven0 * 0.6,
                        "{kind:?} {size}: {smooth} {uneven0}"
                    );
                } else {
                    assert!(smooth < uneven0, "{kind:?} {size}: {smooth} {uneven0}");
                }
                // The field is a sum of octaves, so a few strong
                // spots stand out no more than in any such sum: raw
                // kurtosis near a Gaussian's 3, where the old
                // crystals' stood well above it (docs/notes §856).
                assert!(
                    (2.4..4.2).contains(&kurt0),
                    "{kind:?} {size}: kurtosis {kurt0}"
                );
            }
        }
    }

    /// A Roughness at its default is left out of the file, so a state
    /// from before it is written as it was and keys as it did; another
    /// is kept, and a file without one reads the default.
    #[test]
    fn roughness_is_left_out_at_its_default() {
        let g = Grain {
            amount: 0.4,
            ..Grain::default()
        };
        let json = serde_json::to_value(g).unwrap();
        assert!(json.get("roughness").is_none(), "{json}");
        let back: Grain = serde_json::from_value(json).unwrap();
        assert_eq!(back, g);
        let rough = Grain {
            roughness: 0.8,
            ..g
        };
        let json = serde_json::to_value(rough).unwrap();
        assert!(
            (json["roughness"].as_f64().unwrap() - 0.8).abs() < 1e-6,
            "{json}"
        );
        assert_eq!(serde_json::from_value::<Grain>(json).unwrap(), rough);
    }

    /// Mean, root mean square and the largest magnitude of the green
    /// channel over a grid.
    fn stats(g: &Grain) -> (f32, f32, f32) {
        let steps = 300;
        let (mut sum, mut sq, mut max) = (0.0f64, 0.0f64, 0.0f32);
        for i in 0..steps {
            for j in 0..steps {
                let n = g.at(
                    i as f32 / steps as f32 * 0.02,
                    j as f32 / steps as f32 * 0.02,
                    1.5,
                )[1];
                sum += n as f64;
                sq += (n * n) as f64;
                max = max.max(n.abs());
            }
        }
        let n = (steps * steps) as f64;
        ((sum / n) as f32, (sq / n).sqrt() as f32, max)
    }

    #[test]
    fn the_grain_is_zero_mean_bounded_smooth_and_never_the_same_twice() {
        let g = Grain {
            enabled: true,
            amount: 1.0,
            size: 0.5,
            roughness: ROUGHNESS,
            kind: Kind::Cubic,
        };
        let (mean, rms, max) = stats(&g);
        assert!(mean.abs() < 0.05, "{mean}");
        assert!((0.25..0.6).contains(&rms), "{rms}");
        assert!(max < 2.5, "{max}");
        // Nearby points are alike: a step of a hundredth of a cell.
        let a = g.at(0.3, 0.2, 1.5);
        let b = g.at(0.3 + 0.000005, 0.2, 1.5);
        assert!((a[1] - b[1]).abs() < 0.08, "{a:?} {b:?}");
        // The same place is the same grain, and half the amount is half.
        assert_eq!(g.at(0.3, 0.2, 1.5), a);
        let half = Grain { amount: 0.5, ..g };
        assert!((half.at(0.3, 0.2, 1.5)[1] - a[1] / 2.0).abs() < 1e-6);
        // A cell along is not the same grain again, nor a hundred.
        let cell = 0.5 / 1000.0;
        assert_ne!(g.at(0.3 + cell, 0.2, 1.5), a);
        assert_ne!(g.at(0.3 + 100.0 * cell, 0.2, 1.5), a);
        // The dyes: the channels differ.
        let mut apart = 0;
        for i in 0..50 {
            let n = g.at(0.1 + i as f32 * 0.0003, 0.4, 1.5);
            if (n[0] - n[2]).abs() > 0.02 {
                apart += 1;
            }
        }
        assert!(apart > 10, "{apart}");
        assert!(Grain::default().is_off());
        // Tabular grain is the finer: over a quarter of a cell it
        // changes more, for its spread, than cubic does; and it too is
        // about the amount.
        let tabular = Grain {
            kind: Kind::Tabular,
            ..g
        };
        let (tmean, trms, _) = stats(&tabular);
        assert!(tmean.abs() < 0.05, "{tmean}");
        assert!((0.25..0.6).contains(&trms), "{trms}");
        let fineness = |g: &Grain, rms: f32| {
            let mut d = 0.0;
            for i in 0..400 {
                let u = 0.05 + i as f32 * 0.00013;
                d += (g.at(u, 0.3, 1.5)[1] - g.at(u + cell / 4.0, 0.3, 1.5)[1]).abs();
            }
            d / 400.0 / rms
        };
        assert!(fineness(&tabular, trms) > fineness(&g, rms) * 1.2);
        assert_eq!(Kind::from_name("Tabular"), Some(Kind::Tabular));
        // The weighting: the midtones take more than either end,
        // the ends sit on the floor (30% of the peak, §861 — film's
        // measured 20 to 40%), and the ends (the curve's minimum)
        // are the weakest points there are.
        let peak = Grain::weight(GRAIN_PEAK);
        let dark = Grain::weight(0.05);
        let mid = Grain::weight(0.55);
        let light = Grain::weight(0.95);
        assert!(mid > dark, "{mid} {dark}");
        assert!(mid > light, "{mid} {light}");
        let (shadow_end, highlight_end) = (Grain::weight(0.0), Grain::weight(1.0));
        assert!(
            (shadow_end - peak * GRAIN_FLOOR).abs() < 1e-4,
            "{shadow_end} {peak}"
        );
        assert!(
            (highlight_end - peak * GRAIN_FLOOR).abs() < 1e-4,
            "{highlight_end} {peak}"
        );
        assert!(dark > shadow_end && light > highlight_end, "{dark} {light}");
        for l in 0..=20 {
            let w = Grain::weight(l as f32 / 20.0);
            assert!(w >= shadow_end.min(highlight_end) - 1e-4, "{l} {w}");
        }
        // Applied: nothing leaves 0..1.
        let one = [1.0; 3];
        assert_eq!(Grain::apply(one, [1.0; 3]), [1.0; 3]);
        assert_eq!(Grain::apply([-1.0; 3], [0.0; 3]), [0.0; 3]);
    }

    /// The coverage cut holds the mean at the rails (§861): the
    /// same noise, cut and uncut, on flat fields near black and
    /// near white. Uncut, the clamp eats one side of every swing
    /// and the mean sags inwards; cut, the swing is smaller where
    /// the virtual negative's coverage saturates and the mean
    /// stays. At mid-grey the cut is 1 and nothing changes.
    #[test]
    fn the_level_cut_holds_the_mean_at_the_rails() {
        let g = Grain {
            amount: 1.0,
            size: 0.5,
            ..Grain::default()
        };
        for e in [0.005f32, 0.995] {
            let w = Grain::weight(e);
            let (mut cut_sum, mut plain_sum, mut n) = (0.0f32, 0.0f32, 0u32);
            for i in 0..120 {
                for j in 0..120 {
                    let noise = g.at(i as f32 / 120.0, j as f32 / 120.0, 1.0);
                    cut_sum += Grain::apply(noise, [e; 3])[0];
                    plain_sum += (e + noise[0] * w).clamp(0.0, 1.0);
                    n += 1;
                }
            }
            let cut_err = (cut_sum / n as f32 - e).abs();
            let plain_err = (plain_sum / n as f32 - e).abs();
            assert!(plain_err > 0.0015, "e={e} plain_err={plain_err}");
            assert!(
                cut_err < plain_err * 0.85,
                "e={e} cut_err={cut_err} plain_err={plain_err}"
            );
            assert!(cut_err < 0.01, "e={e} cut_err={cut_err}");
        }
        // Mid-grey: the cut is 1 there, so the application is the
        // old additive one (to an ulp of the luma sum and of
        // `0.65 + 0.35`).
        let noise = [0.3, -0.2, 0.1];
        let w = Grain::weight(0.5);
        let got = Grain::apply(noise, [0.5; 3]);
        for k in 0..3 {
            let want = (0.5 + noise[k] * w).clamp(0.0, 1.0);
            assert!((got[k] - want).abs() < 1e-6, "{k} {} {want}", got[k]);
        }
    }

    /// A flat synthetic patch at `level` with `sigma` of spread:
    /// each channel the sum of three hash uniforms (standard
    /// deviation 1), so the patch measures back what was planted.
    fn patch_at(level: f32, sigma: f32, n: usize, seed: u32) -> Vec<[f32; 3]> {
        (0..n as u32)
            .map(|i| {
                let g = |k: u32| {
                    let mut s = 0.0f32;
                    for m in 0..3 {
                        s += (hash(i, seed * 31 + k * 7 + m, 0x900 + m) >> 8) as f32 / 16_777_215.0
                            * 2.0
                            - 1.0;
                    }
                    s
                };
                [
                    level + sigma * g(0),
                    level + sigma * g(1),
                    level + sigma * g(2),
                ]
            })
            .collect()
    }

    /// The weight's bump without its floor, and the coverage cut:
    /// the two halves of a planted tone law.
    fn bump(l: f32) -> f32 {
        let r = l / GRAIN_PEAK;
        r * r.sqrt() * ((1.0 - l) / (1.0 - GRAIN_PEAK))
    }

    fn cut(l: f32) -> f32 {
        let c = 1.0 - l;
        0.65 + 0.35 * (4.0 * c * (1.0 - c))
    }

    #[test]
    fn a_patch_measures_back_its_level_and_spread() {
        let p = measure_patch(&patch_at(0.5, 0.02, 20_000, 3));
        assert!((p.level - 0.5).abs() < 0.002, "{}", p.level);
        for s in p.sigma {
            assert!((s - 0.02).abs() / 0.02 < 0.05, "{s}");
        }
        // A sum of three uniforms: raw kurtosis 2.6, under a
        // Gaussian's 3, and the channels independent.
        assert!(p.kurtosis > 2.2 && p.kurtosis < 3.0, "{}", p.kurtosis);
        assert!(p.channels.abs() < 0.04, "{}", p.channels);
        let empty = measure_patch(&[]);
        assert_eq!(empty.spread(), 0.0);
        assert_eq!(empty.kurtosis, 0.0);
    }

    #[test]
    fn a_measured_wedge_recovers_a_planted_floor() {
        let levels = [0.02f32, 0.1, 0.25, 0.4, 0.6, 0.75, 0.9, 0.98];
        let shape = |l: f32| (0.20 + 0.80 * bump(l)) * cut(l);
        let top = shape(GRAIN_PEAK);
        let patches: Vec<PatchStats> = levels
            .iter()
            .enumerate()
            .map(|(i, &l)| measure_patch(&patch_at(l, 0.02 * shape(l) / top, 8_000, i as u32 + 1)))
            .collect();
        let cal = calibrate(&patches, 0.0);
        assert!((cal.peak - GRAIN_PEAK).abs() < 0.01, "{}", cal.peak);
        assert!(cal.floor > 0.15 && cal.floor < 0.25, "{}", cal.floor);
    }

    #[test]
    fn the_law_as_measured_reads_back_as_the_law() {
        let levels = [0.02f32, 0.1, 0.25, 0.4, 0.6, 0.75, 0.9, 0.98];
        let top = law_shape(GRAIN_PEAK);
        let patches: Vec<PatchStats> = levels
            .iter()
            .enumerate()
            .map(|(i, &l)| {
                measure_patch(&patch_at(
                    l,
                    0.02 * law_shape(l) / top,
                    8_000,
                    i as u32 + 11,
                ))
            })
            .collect();
        let cal = calibrate(&patches, 0.0);
        assert!((cal.floor - GRAIN_FLOOR).abs() < 0.03, "{}", cal.floor);
        for row in &cal.rows {
            assert!((row.ratio - 1.0).abs() < 0.08, "{row:?}");
        }
    }

    /// The dyes are only partly correlated, as a scanned negative's
    /// are: the shared fraction is the correlation, by construction,
    /// and stays well under the old field's near-unity.
    #[test]
    fn the_channels_share_only_part_of_the_field() {
        for kind in Kind::ALL {
            let g = Grain {
                amount: 1.0,
                size: 0.5,
                kind,
                ..Grain::default()
            };
            let (mut s02, mut s0, mut s2) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..200 {
                for j in 0..200 {
                    let v = g.at(0.1 + i as f32 * 0.00007, 0.1 + j as f32 * 0.00007, 1.5);
                    s02 += v[0] as f64 * v[2] as f64;
                    s0 += v[0] as f64 * v[0] as f64;
                    s2 += v[2] as f64 * v[2] as f64;
                }
            }
            let corr = s02 / (s0 * s2).sqrt();
            assert!(corr < 0.7, "{kind:?} corr {corr}");
            assert!(corr > 0.05, "{kind:?} corr {corr}");
        }
    }

    /// Below 1:1 the grain melts with the footprint instead of
    /// keeping its point-sampled strength: at a pixel four Size
    /// cells wide, most of the fine octaves have averaged away.
    #[test]
    fn the_footprint_melts_the_grain() {
        let g = Grain {
            amount: 1.0,
            size: 0.5,
            ..Grain::default()
        };
        let rms = |fp: f32| {
            let mut sq = 0.0f64;
            for i in 0..200 {
                for j in 0..200 {
                    let v =
                        g.at_footprint(0.1 + i as f32 * 0.00007, 0.1 + j as f32 * 0.00007, 1.5, fp)
                            [1];
                    sq += v as f64 * v as f64;
                }
            }
            (sq / 40000.0).sqrt() as f32
        };
        let plain = rms(0.0);
        let melted = rms(2.0);
        assert!(melted < plain * 0.8, "{melted} vs {plain}");
        assert_eq!(g.at_footprint(0.3, 0.2, 1.5, 0.0), g.at(0.3, 0.2, 1.5));
    }
}
