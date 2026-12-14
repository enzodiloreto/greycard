//! Film emulation in the engine: pack status, verified runtime download
//! (never vendored), cached `greycard_film::Model` construction, and
//! CPU-side per-pixel evaluation over linear Rec.2020 `WorkingImage`
//! buffers (§925).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use greycard_film::{Model, ModelCache, Pack, PackEntry, Params, SPEKTRAFILM, Store};
use lumen_core::image::WorkingImage;
use lumen_edit::film::{Film, Path as FilmPath};
use rayon::prelude::*;
use sha2::{Digest, Sha256};

/// Attribution notice for the CC BY-SA 4.0 spektrafilm profiles.
pub const ATTRIBUTION: &str =
    "Film and paper profiles from spektrafilm by Andrea Volpato (CC BY-SA 4.0).";

/// URL of the CC BY-SA 4.0 license text.
pub const LICENSE_URL: &str = "https://creativecommons.org/licenses/by-sa/4.0/";

/// One film or print stock in an installed pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockInfo {
    pub id: String,
    pub name: String,
    pub is_slide: bool,
    pub target_print: Option<String>,
}

/// Current state of the film pack in the user's cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackStatus {
    pub id: &'static str,
    pub dir: Option<PathBuf>,
    pub installed: bool,
    pub offerable: bool,
    pub has_mirror: bool,
    pub bytes: u64,
    pub films: Vec<StockInfo>,
    pub prints: Vec<StockInfo>,
    pub error: Option<String>,
}

/// Progress reported while downloading a film pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchProgress {
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub files_done: usize,
    pub files_total: usize,
}

/// Outcome of applying the film stage to a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyResult {
    /// Disabled or no stock selected: image untouched.
    Off,
    /// Film emulation applied in place.
    Applied,
    /// Pack is not installed (or failed verification): image passed
    /// through unchanged.
    MissingPack,
    /// Pack is installed, but the requested film or paper id is not in
    /// it: image passed through unchanged.
    MissingStock(String),
}

/// Errors from fetching a film pack.
#[derive(Debug)]
pub enum FetchError {
    NoCacheDir,
    UnstatedLicense {
        id: &'static str,
        count: usize,
        files: String,
        dir: PathBuf,
    },
    NoMirror {
        id: &'static str,
        dir: PathBuf,
    },
    Network {
        file: String,
        message: String,
    },
    Verify {
        file: String,
        why: String,
    },
    Io(std::io::Error),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::NoCacheDir => write!(f, "no cache directory available for the film pack"),
            FetchError::UnstatedLicense {
                id,
                count,
                files,
                dir,
            } => write!(
                f,
                "film pack {id} cannot be downloaded yet: {count} data file(s) have unstated license upstream ({files}). Place a verified pack manually in {}",
                dir.display()
            ),
            FetchError::NoMirror { id, dir } => write!(
                f,
                "film pack {id} has no download mirror configured yet. Place a verified pack manually in {}",
                dir.display()
            ),
            FetchError::Network { file, message } => {
                write!(f, "downloading {file}: {message}")
            }
            FetchError::Verify { file, why } => write!(f, "verifying {file}: {why}"),
            FetchError::Io(e) => write!(f, "writing film pack: {e}"),
        }
    }
}

impl std::error::Error for FetchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            FetchError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for FetchError {
    fn from(e: std::io::Error) -> Self {
        FetchError::Io(e)
    }
}

/// Convert an edit's film evaluation path to the crate's `Path`.
pub fn to_greycard_path(path: FilmPath) -> greycard_film::Path {
    match path {
        FilmPath::Exact => greycard_film::Path::Exact,
        FilmPath::Table => greycard_film::Path::Table,
        FilmPath::Folded => greycard_film::Path::Folded,
    }
}

/// Convert an edit's `Film` settings to `greycard_film::Params` in
/// linear Rec.2020 working space.
pub fn to_greycard_params(film: &Film) -> Params {
    Params {
        exposure_ev: f64::from(film.clamped_exposure_ev()),
        scan_film: film.scan_film,
        ..Params::new()
    }
}

/// Inspect the default `SPEKTRAFILM` pack in the user's cache.
pub fn pack_status() -> PackStatus {
    match Store::user() {
        Ok(store) => pack_status_in(&store, &SPEKTRAFILM),
        Err(e) => PackStatus {
            id: SPEKTRAFILM.id,
            dir: None,
            installed: false,
            offerable: SPEKTRAFILM.offerable(),
            has_mirror: SPEKTRAFILM.mirror.is_some(),
            bytes: SPEKTRAFILM.bytes(),
            films: Vec::new(),
            prints: Vec::new(),
            error: Some(e.to_string()),
        },
    }
}

/// Inspect `entry` inside `store`.
pub fn pack_status_in(store: &Store, entry: &'static PackEntry) -> PackStatus {
    let dir = store.dir(entry);
    let mut status = PackStatus {
        id: entry.id,
        dir: Some(dir),
        installed: false,
        offerable: entry.offerable(),
        has_mirror: entry.mirror.is_some(),
        bytes: entry.bytes(),
        films: Vec::new(),
        prints: Vec::new(),
        error: None,
    };
    if !store.have(entry) {
        return status;
    }
    match store.load(entry) {
        Ok(pack) => {
            status.installed = true;
            status.films = pack
                .films()
                .map(|p| StockInfo {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    is_slide: p.polarity == greycard_film::pack::Polarity::Positive,
                    target_print: p.target_print.clone(),
                })
                .collect();
            status.prints = pack
                .prints()
                .map(|p| StockInfo {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    is_slide: false,
                    target_print: None,
                })
                .collect();
        }
        Err(e) => {
            status.error = Some(e.to_string());
        }
    }
    status
}

/// Fetch `SPEKTRAFILM` into the user's cache, verifying every file
/// before moving the pack into place.
pub fn fetch_default_pack(on_progress: impl FnMut(FetchProgress)) -> Result<PathBuf, FetchError> {
    let store = Store::user().map_err(|_| FetchError::NoCacheDir)?;
    let dir = fetch_pack_into(&store, &SPEKTRAFILM, on_progress)?;
    invalidate_pack_cache();
    Ok(dir)
}

/// RAII guard that removes a staging directory unless disarmed.
struct StagingGuard {
    path: PathBuf,
    keep: bool,
}

impl StagingGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    fn disarm(&mut self) {
        self.keep = true;
    }
}

impl Drop for StagingGuard {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// Fetch `entry` into `store`, downloading into a temporary staging
/// directory, verifying every file's byte count and SHA-256 plus a full
/// `Store::load`, and atomically moving into `store.dir(entry)`.
/// Any failure leaves no partial pack in `store.dir(entry)`.
pub fn fetch_pack_into(
    store: &Store,
    entry: &PackEntry,
    mut on_progress: impl FnMut(FetchProgress),
) -> Result<PathBuf, FetchError> {
    let target = store.dir(entry);
    if !entry.offerable() {
        let files: Vec<&str> = entry.unstated().map(|f| f.path).collect();
        return Err(FetchError::UnstatedLicense {
            id: entry.id,
            count: files.len(),
            files: files.join(", "),
            dir: target,
        });
    }
    let Some(base_url) = entry.mirror else {
        return Err(FetchError::NoMirror {
            id: entry.id,
            dir: target,
        });
    };
    let base_url = base_url.trim_end_matches('/');
    let root = store.root();
    std::fs::create_dir_all(root)?;

    let staging_root = root.join(format!(
        ".staging-{}-{}-{:?}",
        entry.id,
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&staging_root);
    let staging_pack = staging_root.join(entry.id);
    std::fs::create_dir_all(&staging_pack)?;
    let mut guard = StagingGuard::new(staging_root.clone());

    let total_bytes = entry.bytes();
    let files_total = entry.files.len();
    let mut done_bytes = 0u64;

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .new_agent();

    on_progress(FetchProgress {
        done_bytes: 0,
        total_bytes,
        files_done: 0,
        files_total,
    });

    for (idx, file) in entry.files.iter().enumerate() {
        let url = format!("{base_url}/{}", file.path);
        let response = agent.get(&url).call().map_err(|e| FetchError::Network {
            file: file.path.to_string(),
            message: e.to_string(),
        })?;
        let mut reader = response.into_body().into_reader().take(file.bytes + 1);
        let mut buf = Vec::with_capacity(file.bytes as usize);
        let mut hasher = Sha256::new();
        let mut chunk = [0u8; 32 * 1024];
        loop {
            let n = reader.read(&mut chunk).map_err(|e| FetchError::Network {
                file: file.path.to_string(),
                message: e.to_string(),
            })?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.len() as u64 > file.bytes {
                return Err(FetchError::Verify {
                    file: file.path.to_string(),
                    why: format!("exceeded expected size of {} bytes", file.bytes),
                });
            }
            hasher.update(&chunk[..n]);
            done_bytes = done_bytes.saturating_add(n as u64);
            on_progress(FetchProgress {
                done_bytes,
                total_bytes,
                files_done: idx,
                files_total,
            });
        }
        if buf.len() as u64 != file.bytes {
            return Err(FetchError::Verify {
                file: file.path.to_string(),
                why: format!("got {} bytes, expected {}", buf.len(), file.bytes),
            });
        }
        let sha: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if sha != file.sha256 {
            return Err(FetchError::Verify {
                file: file.path.to_string(),
                why: format!("SHA-256 mismatch: got {sha}, expected {}", file.sha256),
            });
        }
        let dest = staging_pack.join(file.path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&dest, &buf)?;
        on_progress(FetchProgress {
            done_bytes,
            total_bytes,
            files_done: idx + 1,
            files_total,
        });
    }

    // Full verification: parse and hash-check the staged pack via Store::load.
    let staged_store = Store::at(&staging_root);
    staged_store.load(entry).map_err(|e| FetchError::Verify {
        file: entry.id.to_string(),
        why: e.to_string(),
    })?;

    // Move into place cleanly.
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    std::fs::rename(&staging_pack, &target)?;
    let _ = std::fs::remove_dir_all(&staging_root);
    guard.disarm();
    Ok(target)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModelKey {
    pack_id: String,
    film: String,
    paper: String,
    scan_film: bool,
    exposure_ev_bits: u32,
}

/// Caches the loaded film `Pack` and the built `Model` + crate-internal
/// `ModelCache` so repeated frames/tiles never rebuild LUT tables.
#[derive(Default)]
pub struct FilmModelCache {
    pack: Option<(PathBuf, Arc<Pack>)>,
    parts: Option<(String, ModelCache)>,
    last: Option<(ModelKey, Arc<Model>)>,
}

impl FilmModelCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear cached pack and models (e.g. after a pack download).
    pub fn clear(&mut self) {
        self.pack = None;
        self.parts = None;
        self.last = None;
    }

    /// Load or return the cached `SPEKTRAFILM` pack from `store`.
    pub fn load_pack(&mut self, store: &Store, entry: &PackEntry) -> Option<Arc<Pack>> {
        let dir = store.dir(entry);
        if let Some((cached_dir, pack)) = &self.pack
            && *cached_dir == dir
        {
            return Some(pack.clone());
        }
        if !store.have(entry) {
            return None;
        }
        match store.load(entry) {
            Ok(pack) => {
                let pack = Arc::new(pack);
                self.pack = Some((dir, pack.clone()));
                self.parts = None;
                self.last = None;
                Some(pack)
            }
            Err(e) => {
                log::warn!("film pack {} failed to load: {e}", entry.id);
                None
            }
        }
    }

    /// Build or return the cached `Model` for `(pack, film)`.
    pub fn model_for(
        &mut self,
        pack: &Arc<Pack>,
        film: &Film,
    ) -> Result<Arc<Model>, greycard_film::Error> {
        let ev = film.clamped_exposure_ev();
        let pack_id = pack.id();
        let key = ModelKey {
            pack_id: pack_id.clone(),
            film: film.film.clone(),
            paper: if film.scan_film {
                String::new()
            } else {
                film.paper.clone()
            },
            scan_film: film.scan_film,
            exposure_ev_bits: ev.to_bits(),
        };
        if let Some((cached_key, model)) = &self.last
            && *cached_key == key
        {
            return Ok(model.clone());
        }
        let needs_new_parts = !matches!(&self.parts, Some((id, _)) if *id == pack_id);
        if needs_new_parts {
            self.parts = Some((pack_id, ModelCache::new(pack.clone())));
        }
        let params = to_greycard_params(film);
        let parts = &mut self.parts.as_mut().expect("parts initialized").1;
        let model = Arc::new(parts.model(&film.film, &film.paper, &params)?);
        self.last = Some((key, model.clone()));
        Ok(model)
    }
}

fn global_cache() -> &'static Mutex<FilmModelCache> {
    static CACHE: OnceLock<Mutex<FilmModelCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(FilmModelCache::new()))
}

/// Drop the global pack/model cache so the next develop picks up a
/// newly downloaded or placed pack.
pub fn invalidate_pack_cache() {
    if let Ok(mut guard) = global_cache().lock() {
        guard.clear();
    }
}

/// Apply film emulation in place on a linear Rec.2020 `WorkingImage`
/// using the user's cached `SPEKTRAFILM` pack.
///
/// Degrades gracefully: when disabled, or when the pack or stock is
/// missing, the image is left bit-identical and the reason is returned.
pub fn apply(image: &mut WorkingImage, film: &Film) -> ApplyResult {
    if film.is_off() {
        return ApplyResult::Off;
    }
    let Ok(store) = Store::user() else {
        return ApplyResult::MissingPack;
    };
    let mut cache = global_cache().lock().unwrap_or_else(|e| e.into_inner());
    let Some(pack) = cache.load_pack(&store, &SPEKTRAFILM) else {
        return ApplyResult::MissingPack;
    };
    apply_with_pack(image, film, &pack, &mut cache)
}

/// Apply film emulation in place using an explicit `Pack` and cache.
pub fn apply_with_pack(
    image: &mut WorkingImage,
    film: &Film,
    pack: &Arc<Pack>,
    cache: &mut FilmModelCache,
) -> ApplyResult {
    if film.is_off() {
        return ApplyResult::Off;
    }
    let model = match cache.model_for(pack, film) {
        Ok(m) => m,
        Err(greycard_film::Error::Stock { id, why }) => {
            log::warn!("film stock {id:?} unavailable: {why}");
            return ApplyResult::MissingStock(id);
        }
        Err(e) => {
            log::warn!("film model build failed: {e}");
            return ApplyResult::MissingStock(film.film.clone());
        }
    };
    let path = to_greycard_path(film.path);
    let row_floats = image.width.max(1) * WorkingImage::CHANNELS;
    image
        .data
        .par_chunks_mut(row_floats)
        .for_each(|row| model.render_pixels(row, path));
    ApplyResult::Applied
}

/// Check whether `pack_dir` contains a valid `SPEKTRAFILM` pack.
pub fn verify_pack_at(root: &Path, entry: &PackEntry) -> Result<Pack, greycard_film::Error> {
    Store::at(root).load(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use greycard_film::BANDS;
    use greycard_film::pack::{NeutralFilters, Profile, SpectraTable, layout};
    use greycard_film::store::{CC_BY_SA_4, PackFile};
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::net::TcpListener;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lumen-engine-film-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        lumen_core::testing::remove_dir_retry(&dir);
        dir
    }

    fn synthetic_profile_json(id: &str, is_film: bool) -> String {
        let band = |l: usize, c: usize| {
            let centre = [61usize, 36, 14][c];
            (-(((l as f64 - centre as f64) / 6.0).powi(2))).exp()
        };
        let wavelengths: Vec<f64> = (0..BANDS).map(|i| 380.0 + 5.0 * i as f64).collect();
        let log_sens: Vec<[f64; 3]> = (0..BANDS)
            .map(|l| std::array::from_fn(|c| (band(l, c) + 1e-6).log10() - 0.75))
            .collect();
        let chan_dens: Vec<[f64; 3]> = (0..BANDS)
            .map(|l| std::array::from_fn(|c| band(l, c)))
            .collect();
        let base_dens = vec![0.05; BANDS];
        let mid_dens = vec![0.5; BANDS];
        let log_exp: Vec<f64> = (0..64).map(|i| -3.0 + 7.0 * i as f64 / 63.0).collect();
        let dens_curves: Vec<[f64; 3]> = log_exp
            .iter()
            .map(|&x| {
                let v = 0.1 + 2.5 * greycard_film::curves::norm_cdf(x / 1.5);
                [v, v, v]
            })
            .collect();
        let val = serde_json::json!({
            "metadata": {
                "version": "0.3.4",
                "copyright": "test",
                "created": "2026-01-01",
                "license": "CC BY-SA 4.0"
            },
            "info": {
                "stock": id,
                "name": if is_film { "Test Film" } else { "Test Paper" },
                "type": "negative",
                "support": if is_film { "film" } else { "paper" },
                "stage": if is_film { "filming" } else { "printing" },
                "use": "still",
                "antihalation": "weak",
                "target_print": if is_film { serde_json::json!("test_paper") } else { serde_json::Value::Null },
                "channel_model": "color",
                "densitometer": "status_M",
                "log_sensitivity_density_over_min": 0.2,
                "reference_illuminant": "D55",
                "viewing_illuminant": "D50"
            },
            "data": {
                "wavelengths": wavelengths,
                "log_sensitivity": log_sens,
                "channel_density": chan_dens,
                "base_density": base_dens,
                "midscale_neutral_density": mid_dens,
                "log_exposure": log_exp,
                "density_curves": dens_curves,
                "density_curves_model": {
                    "model_type": "cdfs",
                    "centers": [[0.0], [0.0], [0.0]],
                    "amplitudes": [[2.4], [2.4], [2.4]],
                    "sigmas": [[0.7], [0.7], [0.7]]
                }
            }
        });
        serde_json::to_string(&val).unwrap()
    }

    fn write_f16_npy(shape: &[usize], values: &[f32]) -> Vec<u8> {
        let shape_str = shape
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let mut header =
            format!("{{'descr': '<f2', 'fortran_order': False, 'shape': ({shape_str}), }}");
        while (10 + header.len() + 1) % 64 != 0 {
            header.push(' ');
        }
        header.push('\n');
        let mut out = Vec::new();
        out.extend_from_slice(b"\x93NUMPY\x01\x00");
        out.extend_from_slice(&(header.len() as u16).to_le_bytes());
        out.extend_from_slice(header.as_bytes());
        for &v in values {
            out.extend_from_slice(&half::f16::from_f32(v).to_le_bytes());
        }
        out
    }

    fn synthetic_pack() -> Arc<Pack> {
        let film_json = synthetic_profile_json("test_film", true);
        let paper_json = synthetic_profile_json("test_paper", false);
        let film = Profile::from_json(film_json.as_bytes(), "test_film").unwrap();
        let paper = Profile::from_json(paper_json.as_bytes(), "test_paper").unwrap();
        let side = 8;
        let values = vec![1.0f32; side * side * BANDS];
        let spectra =
            SpectraTable::from_npy(&write_f16_npy(&[side, side, BANDS], &values)).unwrap();
        let mut profiles = BTreeMap::new();
        profiles.insert(film.id.clone(), film);
        profiles.insert(paper.id.clone(), paper);
        Arc::new(Pack {
            profiles,
            neutral_filters: NeutralFilters::default(),
            kg3: [1.0; BANDS],
            spectra,
            hashes: BTreeMap::new(),
        })
    }

    #[test]
    fn stage_off_is_bit_identical() {
        let pack = synthetic_pack();
        let mut cache = FilmModelCache::new();
        let orig = WorkingImage::from_data(
            2,
            2,
            vec![
                0.18, 0.18, 0.18, 0.5, 0.2, 0.1, 0.0, 0.0, 0.0, 1.2, 0.8, 0.4,
            ],
        )
        .unwrap();
        let mut img = orig.clone();
        let film = Film {
            enabled: false,
            film: "test_film".into(),
            paper: "test_paper".into(),
            ..Default::default()
        };
        assert_eq!(
            apply_with_pack(&mut img, &film, &pack, &mut cache),
            ApplyResult::Off
        );
        assert_eq!(
            img.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            orig.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn stage_on_matches_direct_greycard_film_model_render() {
        let pack = synthetic_pack();
        let mut cache = FilmModelCache::new();
        let pixels = vec![
            0.184, 0.184, 0.184, 0.5, 0.2, 0.1, 0.02, 0.4, 0.8, 1.2, 0.8, 0.4,
        ];
        for path in [FilmPath::Exact, FilmPath::Table, FilmPath::Folded] {
            for scan_film in [false, true] {
                let film = Film {
                    enabled: true,
                    film: "test_film".into(),
                    paper: "test_paper".into(),
                    scan_film,
                    exposure_ev: 0.5,
                    path,
                };
                let mut img = WorkingImage::from_data(2, 2, pixels.clone()).unwrap();
                assert_eq!(
                    apply_with_pack(&mut img, &film, &pack, &mut cache),
                    ApplyResult::Applied
                );
                let direct =
                    Model::new(&pack, "test_film", "test_paper", &to_greycard_params(&film))
                        .unwrap();
                let gc_path = to_greycard_path(path);
                for (i, px) in pixels.as_chunks::<3>().0.iter().enumerate() {
                    let want = direct
                        .render(
                            [f64::from(px[0]), f64::from(px[1]), f64::from(px[2])],
                            gc_path,
                        )
                        .map(|v| v as f32);
                    let got = &img.data[i * 3..i * 3 + 3];
                    assert_eq!(
                        got, want,
                        "mismatch at pixel {i} path={path:?} scan={scan_film}"
                    );
                }
            }
        }
    }

    #[test]
    fn missing_stock_passes_through_unchanged() {
        let pack = synthetic_pack();
        let mut cache = FilmModelCache::new();
        let orig = WorkingImage::from_data(1, 1, vec![0.2, 0.3, 0.4]).unwrap();
        let mut img = orig.clone();
        let film = Film {
            enabled: true,
            film: "nonexistent_stock".into(),
            paper: "test_paper".into(),
            ..Default::default()
        };
        assert_eq!(
            apply_with_pack(&mut img, &film, &pack, &mut cache),
            ApplyResult::MissingStock("nonexistent_stock".into())
        );
        assert_eq!(img, orig);
    }

    #[test]
    fn fetch_downloads_verifies_and_installs_atomically() {
        let root = scratch("fetch-ok");
        let store = Store::at(&root);

        let film_json = synthetic_profile_json("test_film", true).into_bytes();
        let paper_json = synthetic_profile_json("test_paper", false).into_bytes();
        let mut kg3 = String::new();
        for i in 0..50 {
            kg3.push_str(&format!("{}, {}\n", 250 + 15 * i, 0.9 - 0.01 * i as f64));
        }
        let side = 4;
        let table = vec![0.5f32; side * side * BANDS];
        let files: Vec<(&'static str, Vec<u8>)> = vec![
            (layout::LICENSE, b"CC BY-SA 4.0\n".to_vec()),
            (
                layout::NEUTRAL_FILTERS,
                br#"{"test_paper": {"TH-KG3": {"test_film": [0.0, 60.0, 50.0]}}}"#.to_vec(),
            ),
            (layout::KG3, kg3.into_bytes()),
            (layout::SPECTRA, write_f16_npy(&[side, side, BANDS], &table)),
            ("profiles/test_film.json", film_json),
            ("profiles/test_paper.json", paper_json),
        ];

        let mut pinned = Vec::new();
        let mut served = BTreeMap::new();
        for (rel, bytes) in files {
            let sha: String = Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            pinned.push(PackFile {
                path: rel,
                bytes: bytes.len() as u64,
                sha256: Box::leak(sha.into_boxed_str()),
                license: CC_BY_SA_4,
            });
            served.insert(format!("/{rel}"), bytes);
        }

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let served_clone = served.clone();
        let server = std::thread::spawn(move || {
            for _ in 0..served_clone.len() {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req = [0u8; 1024];
                let n = stream.read(&mut req).unwrap();
                let first_line = std::str::from_utf8(&req[..n])
                    .unwrap()
                    .lines()
                    .next()
                    .unwrap();
                let path = first_line.split_whitespace().nth(1).unwrap();
                let body = &served_clone[path];
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
            }
        });

        let mirror: &'static str = Box::leak(format!("http://{addr}").into_boxed_str());
        let entry = PackEntry {
            id: "test-pack",
            source: "local test",
            mirror: Some(mirror),
            files: Box::leak(pinned.into_boxed_slice()),
        };

        let mut updates = Vec::new();
        let installed_dir = fetch_pack_into(&store, &entry, |p| updates.push(p)).unwrap();
        server.join().unwrap();

        assert_eq!(installed_dir, store.dir(&entry));
        assert!(store.have(&entry));
        let pack = store.load(&entry).unwrap();
        assert_eq!(pack.films().count(), 1);
        assert_eq!(pack.prints().count(), 1);
        assert_eq!(updates.last().unwrap().files_done, entry.files.len());
        assert_eq!(updates.last().unwrap().done_bytes, entry.bytes());

        // Bad hash must fail and leave no partial pack in target.
        let root_bad = scratch("fetch-bad");
        let store_bad = Store::at(&root_bad);
        let listener_bad = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr_bad = listener_bad.local_addr().unwrap();
        let server_bad = std::thread::spawn(move || {
            let (mut stream, _) = listener_bad.accept().unwrap();
            let mut req = [0u8; 1024];
            let _ = stream.read(&mut req);
            let body = b"CORRUPTED!!XX";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        });
        let mirror_bad: &'static str = Box::leak(format!("http://{addr_bad}").into_boxed_str());
        let entry_bad = PackEntry {
            mirror: Some(mirror_bad),
            ..entry
        };
        let err = fetch_pack_into(&store_bad, &entry_bad, |_| {}).unwrap_err();
        server_bad.join().unwrap();
        assert!(matches!(err, FetchError::Verify { .. }));
        assert!(!store_bad.dir(&entry_bad).exists());

        lumen_core::testing::remove_dir_retry(&root);
        lumen_core::testing::remove_dir_retry(&root_bad);
    }

    #[test]
    fn default_spektrafilm_entry_reports_blocker_cleanly() {
        let root = scratch("spektrafilm-blocker");
        let store = Store::at(&root);
        let err = fetch_pack_into(&store, &SPEKTRAFILM, |_| {}).unwrap_err();
        assert!(matches!(
            err,
            FetchError::UnstatedLicense { .. } | FetchError::NoMirror { .. }
        ));
        assert!(!store.dir(&SPEKTRAFILM).exists());
        lumen_core::testing::remove_dir_retry(&root);
    }
}
