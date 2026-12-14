# §925. Film emulation in the editor

`crates/greycard-film` (§908, §916) ported spektrafilm's per-pixel film,
print, and scan model as a standalone layer-0 crate with no consumer.
This note records how it is wired into `lumen-edit`, `lumen-engine`,
`lumen-cli`, `lumen-slint`, and `lumen-ui`.

## Why engine and UI, never core

`lumen-core` must never depend on a UI toolkit, a tone-mapping choice, or
an edit schema. Film emulation is a tone-mapping and look choice, so
`greycard-film` stays at layer 0 (`lumen-core` is dev-only for its tests)
and is consumed by `lumen-engine` (layer 4). `lumen-edit` holds plain
data only and never depends on `greycard-film`.

## Edit schema (level 26)

`Edit.film` (`crates/lumen-edit/src/film.rs`) is added as schema level 26
(`KNOWN` 25 → 26), omitted from sidecars at its default (`enabled: false`,
empty film and paper ids, `scan_film: false`, `exposure_ev: 0.0`,
`path: Path::Table`). Any pre-26 sidecar loads with `film` disabled and
produces bit-identical output.

- **Default `path`: `Table`** (33³ baked 3D tables over CMY density,
  ΔE ≤ 0.017 vs `Exact` per §916). Chosen over `Exact` for interactive
  develop speed; `Exact` and `Folded` remain selectable per edit.
- **`exposure_ev` in v1:** included as a single `f32` field (±4 EV slider
  range, clamped on read and apply) because camera exposure compensation
  into the film's H&D curve is the primary creative control of a film
  stock.
- `Section::Film` joins presets, sync, history descriptions, and section
  resets.

## Pack acquisition and CC BY-SA 4.0 handling

The spektrafilm profiles are CC BY-SA 4.0 (Andrea Volpato) and are never
vendored into this GPL-3.0-or-later repository or binary. `lumen-engine::film`
provides:

- `pack_status()` / `pack_status_in()` over `greycard_film::Store`.
- `fetch_pack_into()` / `fetch_default_pack()`: downloads each pinned file
  into a sibling staging directory (with an RAII cleanup guard so offline
  errors, size overflows, or SHA-256 mismatches leave no partial pack),
  verifies every file's byte count and SHA-256 and runs `Store::load`
  before moving the pack into place, and reports progress through the
  worker (`Job::FetchFilmPack` → `Outcome::FilmPackFetching` /
  `FilmPackFetched` / `FilmPackFetchFailed`) into the top-bar Jobs list.
- `lumen film [--fetch]` in `lumen-cli` calls the same engine functions
  and prints the CC BY-SA 4.0 attribution.

**Blocker / open decision:** `SPEKTRAFILM` in `crates/greycard-film/src/store.rs`
currently has `mirror: None` and three auxiliary data files
(`neutral_print_filters.json`, `KG3.csv`, `irradiance_xy_tc.npy`) marked
`FileLicense::Unstated`, so `SPEKTRAFILM.offerable()` is `false`. Until a
host/mirror URL is approved and those licenses are settled, the downloader
refuses cleanly with an actionable error naming the user cache path where
a verified pack may be placed manually.

## Engine stage, caching, and graceful degradation

`Stage::Film(lumen_edit::Film)` runs in the linear Rec.2020 develop walk
right after `Keep::Developed` and before `Stage::Finish` (for viewport,
export, and reduced develops; omitted when `edit.film.is_off()`).
Placing it after `Keep::Developed` means film adjustments start from the
kept developed frame without re-running demosaic, denoise, detail, or
sharpen.

- **CPU-only v1:** runs in parallel across row chunks via Rayon using
  `greycard_film::Model::render_pixels` (`Params::new()` = linear Rec.2020
  in/out, unencoded). When GPU develop stages precede it, `walk::device_run`
  downloads the buffer to `Buf::Working` before `Stage::Film`.
- **Caching:** `FilmModelCache` caches both the loaded `Arc<Pack>` and the
  built `Arc<Model>` (backed by `greycard_film::ModelCache`), keyed by
  `(pack_id, film, paper, scan_film, exposure_ev)`.
- **Graceful degradation:** if the pack is absent or a stored profile id
  is not in the pack, `Stage::Film` passes the image through unchanged and
  surfaces `Outcome::FilmPackMissing` so the Film section can display a
  notice without failing the develop.

## Deferred

- GPU shader evaluation of the baked 3D tables (with CPU parity test).
- Spatial and random parts of film simulation (spatial halation, grain,
  dust, scanner blur).
- Additional `greycard_film::Params` knobs (density curve gamma, coupler
  amount, enlarger Y/M filter shifts, print exposure).
