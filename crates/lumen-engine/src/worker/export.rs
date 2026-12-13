//! The export path: opening a frame for it, and writing its picture.

use super::*;
use crate::walk::NoLearned;

/// What an export's walk fails with when its set's cancel stopped it
/// ([`WorkerModels::stop`]): the worker counts the frame as canceled,
/// never as failed, and says nothing of it.
pub(crate) const STOPPED: &str = "stopped: the set was canceled";

/// What an export's frame fails with when its walk gave way to an
/// open or develop queued behind it (§852): nothing is written, and
/// the frame goes back to the front of the queue whole.
pub(crate) const DEFERRED: &str = "deferred: a develop or open is waiting";

/// The open file to be written to `path` under `edit` at `turn`:
/// walked through its stage list for the export from what the window's
/// walks kept, `held`, and finished under the sheet's `settings`. The
/// walk resumes from a copy of the window's points, sharing their
/// pictures: what it keeps and lets go of in resuming is the copy's, so
/// the window's points (on the device too) are as they were for its
/// next develop. With `gpu` the export's device stages run there as the
/// viewport's do, so the viewport's points serve it; without one it
/// resumes only from a point the CPU made. The file to write, and what
/// of the edit was left out.
#[allow(clippy::too_many_arguments)]
pub(super) fn export_open(
    edit: &Edit,
    turn: u8,
    input: Option<&Input>,
    held: Option<&FrameKept>,
    models: &mut WorkerModels<'_>,
    lenses: Option<&lumen_lens::Database>,
    gpu: &mut Option<lumen_gpu::Context>,
    gpu_finish: Option<&dyn lumen_render::export::GpuFinish>,
    written: Written,
) -> Result<(Unwritten, Vec<String>), String> {
    let Some(f) = input else {
        return Err("no file is open".into());
    };
    let (rendered, left_out) = render_open(
        edit,
        turn,
        f,
        held,
        models,
        lenses,
        gpu,
        gpu_finish,
        &written.settings,
    )?;
    unless_stopped(&models.stop)?;
    // A develop or open sent while it walked or finished (§852): the
    // frame is deferred whole, its file not yet written.
    if models
        .pending
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
        return Err(DEFERRED.to_string());
    }
    let lens = lens_named(f, edit, lenses);
    let unwritten = Unwritten {
        rendered,
        edit: edit.clone(),
        written,
        lens,
        developed: crate::memory::pixels(&f.walked().facts(turn)),
    };
    Ok((unwritten, left_out))
}

/// [`export_open`]'s pixels, with what of the edit was left out.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_open(
    edit: &Edit,
    turn: u8,
    input: &Input,
    held: Option<&FrameKept>,
    models: &mut WorkerModels<'_>,
    lenses: Option<&lumen_lens::Database>,
    gpu: &mut Option<lumen_gpu::Context>,
    gpu_finish: Option<&dyn lumen_render::export::GpuFinish>,
    settings: &lumen_render::export::Settings,
) -> Result<(lumen_render::export::Rendered, Vec<String>), String> {
    let mut kept = held.map(|h| h.kept.clone()).unwrap_or_default();
    let (image, finish, mut left_out) = walk_for_export(
        input.walked(),
        edit,
        turn,
        models,
        lenses,
        settings,
        &mut kept,
        gpu,
    )?;
    drop(kept);
    let give_way = models_give_way(models);
    let rendered = timed_finish(&image, edit, &finish, settings, gpu_finish, Some(&give_way))?;
    left_out.extend(lens_left_out(input, edit, lenses));
    Ok((rendered, left_out))
}

/// The folders of `dir` not yet on the disk, `dir` first and up to the
/// first that is: what making it makes.
pub(super) fn missing_dirs(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    dir.ancestors()
        .take_while(|d| !d.as_os_str().is_empty() && !d.exists())
        .map(std::path::Path::to_path_buf)
        .collect()
}

/// The folders `made` ([`missing_dirs`]) taken away again, the
/// innermost first, as far as each is empty: one that is not (another
/// frame wrote into it meanwhile) stops it, and is left with those above.
pub(super) fn remove_made(made: &[std::path::PathBuf]) {
    for dir in made {
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
    }
}

/// [`STOPPED`] once `stop` is set: checked again after the finish,
/// before the file is handed to be written, so a cancel in it writes
/// nothing.
fn unless_stopped(stop: &lumen_core::stop::Stop) -> Result<(), String> {
    if stop.is_stopped() {
        return Err(STOPPED.to_string());
    }
    Ok(())
}

/// Where and how an export's file is written: the sheet's `settings`,
/// at `path`, with the source's EXIF from `metadata`, its capture times
/// moved by the frame's `time_shift`, and the frame's own words, `said`.
pub(super) struct Written {
    pub settings: lumen_render::export::Settings,
    pub path: PathBuf,
    pub source: Option<PathBuf>,
    pub metadata: Option<Arc<lumen_core::decode::RawMetadata>>,
    pub time_shift: i64,
    pub said: lumen_render::export::Rights,
}

/// A frame's file, its pixels finished and not yet written: all of it
/// its own, so it is written off the worker ([`super::writer`]). The
/// finish stays on the worker: it runs on every core already, and
/// moved beside the next develop it slowed that develop as much as it
/// saved and held the frame's floats, not its bytes (§761's batch,
/// 2026-11-28).
pub(super) struct Unwritten {
    rendered: lumen_render::export::Rendered,
    edit: Edit,
    written: Written,
    lens: Option<lumen_core::exif::LensName>,
    /// The frame's own pixels, as developed ([`crate::memory::pixels`]),
    /// whatever size it is written at.
    developed: u64,
}

impl Unwritten {
    /// The file encoded and written: its size and the BLAKE3 of its
    /// bytes, in hex, hashed as they went to the disk.
    pub fn write(&self) -> Result<(u64, String), String> {
        write_rendered(&self.rendered, &self.edit, &self.written, self.lens.clone())
    }

    /// The frame's own pixels, as developed: what the develop of a
    /// frame like it is priced by.
    pub fn developed(&self) -> u64 {
        self.developed
    }

    /// The bytes it holds while it is written: its pixels, and the file
    /// encoded in memory before it goes to the disk
    /// ([`encoded_reckoning`]).
    pub fn held(&self) -> u64 {
        let pixels = match &self.rendered.pixels {
            lumen_render::export::Pixels::Eight(p) => p.len() as u64,
            lumen_render::export::Pixels::Sixteen(p) => 2 * p.len() as u64,
        };
        let settings = &self.written.settings;
        let packet = settings.metadata != lumen_render::export::Metadata::None;
        pixels.saturating_add(encoded_reckoning(settings.format, pixels, packet))
    }
}

/// What an encode of `pixels` bytes holds in memory beside them, at
/// most, in `format`, `packet` when the file carries metadata
/// ([`lumen_render::export::write`]): a TIFF and a WebP (lossless
/// here) as large as the pixels; a PNG as large, compressed or not, and
/// a JPEG half as large at the most, each twice over when its XMP packet
/// is put in, which copies the file.
pub(super) fn encoded_reckoning(
    format: lumen_render::export::Format,
    pixels: u64,
    packet: bool,
) -> u64 {
    use lumen_render::export::Format;
    let copies = if packet { 2 } else { 1 };
    match format {
        Format::Tiff | Format::Tiff8 | Format::WebP => pixels,
        Format::Png => pixels.saturating_mul(copies),
        Format::Jpeg => (pixels / 2).saturating_mul(copies),
    }
}

/// The lens picked by hand that the export goes without, when it does
/// ([`crate::lens::left_out`]).
fn lens_left_out(
    input: &Input,
    edit: &Edit,
    lenses: Option<&lumen_lens::Database>,
) -> Option<String> {
    let (make, model, shot) = input.identity();
    crate::lens::left_out((make, model, shot, input.is_raw()), &edit.lens, lenses)
}

/// The lens the export names where its source names none
/// ([`crate::lens::named`]).
fn lens_named(
    input: &Input,
    edit: &Edit,
    lenses: Option<&lumen_lens::Database>,
) -> Option<lumen_core::exif::LensName> {
    let (make, model, shot) = input.identity();
    crate::lens::named((make, model, shot, input.is_raw()), &edit.lens, lenses)
}

/// A set frame's edit with its learned-denoiser blend seeded from the
/// raw's ISO when it has no sidecar yet, as its first open would.
pub(super) fn seeded(edit: &Edit, seed: bool, input: Option<&Input>) -> Edit {
    let mut edit = edit.clone();
    if seed && let Some(Input::Raw(f)) = input {
        edit.noise.learned_strength = Noise::blend_for_iso(f.shot.iso);
    }
    edit
}

/// A frame of a set that is not the open file: opened, walked through
/// its stage list for the export ([`walk_export`]), and finished for
/// `path`, the open file's base and learned pair left as they were for
/// the next develop. The edit it is written under, the file to write,
/// and what of the edit was left out. With `gpu`, its device stages run
/// there.
#[allow(clippy::too_many_arguments)]
pub(super) fn export_other(
    frame: &crate::queue::Frame,
    ai: &mut Ai,
    cache: Option<&lumen_ai::DenoiseCache>,
    lenses: Option<&lumen_lens::Database>,
    gpu: &mut Option<lumen_gpu::Context>,
    gpu_finish: Option<&dyn lumen_render::export::GpuFinish>,
    deliver: &Deliver,
    settings: &lumen_render::export::Settings,
    (path, stop, pending): (
        &std::path::Path,
        &lumen_core::stop::Stop,
        &std::sync::Arc<std::sync::atomic::AtomicBool>,
    ),
) -> Result<(Edit, Unwritten, Vec<String>), String> {
    let (input, metadata) = timed_open(&frame.source).map_err(|e| format!("{e:#}"))?;
    let edit = seeded(&frame.edit, frame.seed_blend, Some(&input));
    ai.forget(Some(frame.source.clone()));
    let lens_words = lens_left_out(&input, &edit, lenses);
    let lens = lens_named(&input, &edit, lenses);
    let developed = crate::memory::pixels(&input.walked().facts(frame.turn % 4));
    // A set frame is no develop of the window's: its fills are said
    // under the generation no develop has.
    let mut models = WorkerModels::new(ai, cache, deliver, 0)
        .with_stop(stop.clone())
        .with_pending(pending.clone());
    let (rendered, mut left_out) = walk_export(
        input,
        &edit,
        frame.turn % 4,
        &mut models,
        lenses,
        gpu,
        gpu_finish,
        settings,
    )?;
    left_out.extend(lens_words);
    unless_stopped(stop)?;
    if models
        .pending
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
        return Err(DEFERRED.to_string());
    }
    let unwritten = Unwritten {
        rendered,
        edit: edit.clone(),
        written: Written {
            settings: settings.clone(),
            path: path.to_path_buf(),
            source: Some(frame.source.clone()),
            metadata: Some(Arc::new(metadata)),
            time_shift: frame.time_shift,
            said: (*frame.said).clone(),
        },
        lens,
        developed,
    };
    Ok((edit, unwritten, left_out))
}

/// `input` walked under `edit` at `turn` through its stage list for
/// the export, from nothing kept, with `models`'s models and on `gpu`
/// where the plan puts a stage there, and finished under the sheet's
/// `settings` with its border and mark: the file's pixels. Beside
/// them, what of the edit was left out, in [`left_out_of`]'s words and
/// then [`learned_masks`]'.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_export(
    input: Input,
    edit: &Edit,
    turn: u8,
    models: &mut WorkerModels<'_>,
    lenses: Option<&lumen_lens::Database>,
    gpu: &mut Option<lumen_gpu::Context>,
    gpu_finish: Option<&dyn lumen_render::export::GpuFinish>,
    settings: &lumen_render::export::Settings,
) -> Result<(lumen_render::export::Rendered, Vec<String>), String> {
    let mut kept = crate::walk::Kept::new();
    let (image, finish, left_out) = walk_for_export(
        input.walked(),
        edit,
        turn,
        models,
        lenses,
        settings,
        &mut kept,
        gpu,
    )?;
    drop(kept);
    let give_way = models_give_way(models);
    let rendered = timed_finish(&image, edit, &finish, settings, gpu_finish, Some(&give_way))?;
    Ok((rendered, left_out))
}

/// The export's device finisher (§854): the viewport's Renderer on
/// the worker's lent device, finishing the picture the CPU pre-core
/// fitted with the shader the viewport proves. Cached beside the
/// device it was made from — a Renderer compiles its pipelines
/// once, and no frame's finish should pay that again. A job it
/// declines, and any error or lost device in it, is the CPU
/// finish's: the frame is never the worse for asking.
pub(crate) struct GpuFinisher {
    /// The device it was made from, as an address: a device given
    /// back and another lent makes a new finisher of the slot.
    key: usize,
    /// The Renderer, and whether it holds a guide plane.
    inner: std::sync::Mutex<(lumen_viewport::render::Renderer, bool)>,
    /// The device's largest texture side (pub(crate) so a test can
    /// stand in a smaller device and tile a small picture, §863).
    pub(crate) most_side: u32,
}

/// The guide plane cropped to one export tile (§867): the texels
/// the tile reads, resampled bilinearly at the crop's fractional
/// texel offset, the tile's own `scale` kept. The shader samples a
/// source position by `pos / scale`, and under the tile's lie the
/// position is the crop's, so texel `j` of the crop must hold the
/// plane's value at texel-coordinate `crop_origin / scale + j` —
/// which is what is sampled here. The half-texel the shader's edge
/// clamp misreads at the crop's rim falls inside the tile's halo,
/// which the stitch discards.
fn crop_guide(
    guide: &lumen_render::finish::Guide,
    cx0: u32,
    cy0: u32,
    cw: u32,
    ch: u32,
) -> lumen_render::finish::Guide {
    let s = guide.scale.max(1) as f32;
    let (gx0, gy0) = (cx0 as f32 / s, cy0 as f32 / s);
    let gw = ((cw as f32 / s).ceil() as usize + 1).max(1);
    let gh = ((ch as f32 / s).ceil() as usize + 1).max(1);
    let sample = |u: f32, v: f32| -> f32 {
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let cx = |t: f32| (t as isize).clamp(0, guide.width as isize - 1) as usize;
        let cy = |t: f32| (t as isize).clamp(0, guide.height as isize - 1) as usize;
        let (xa, xb) = (cx(x0), cx(x0 + 1.0));
        let (ya, yb) = (cy(y0), cy(y0 + 1.0));
        let a = guide.data[ya * guide.width + xa];
        let b = guide.data[ya * guide.width + xb];
        let c = guide.data[yb * guide.width + xa];
        let d = guide.data[yb * guide.width + xb];
        let top = a + (b - a) * fx;
        let bottom = c + (d - c) * fx;
        top + (bottom - top) * fy
    };
    let mut data = Vec::with_capacity(gw * gh);
    for j in 0..gh {
        for i in 0..gw {
            data.push(sample(gx0 + i as f32, gy0 + j as f32));
        }
    }
    lumen_render::finish::Guide {
        width: gw,
        height: gh,
        scale: guide.scale,
        data,
        range: guide.range,
        picture: None,
    }
}

impl GpuFinisher {
    fn new(ctx: &lumen_gpu::Context) -> Option<Self> {
        let key = ctx.device() as *const _ as usize;
        let most_side = ctx.device().limits().max_texture_dimension_2d;
        let renderer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lumen_viewport::render::Renderer::new(ctx.device(), ctx.queue())
        }))
        .ok()?;
        Some(Self {
            key,
            inner: std::sync::Mutex::new((renderer, false)),
            most_side,
        })
    }
}

/// The slot's finisher for the lent device, made if the slot holds
/// none for it: none when no device is lent or it is lost — the slot
/// keeps what it holds for the device's return.
pub(crate) fn finisher_for<'a>(
    gpu: &Option<lumen_gpu::Context>,
    slot: &'a mut Option<GpuFinisher>,
) -> Option<&'a dyn lumen_render::export::GpuFinish> {
    let ctx = gpu.as_ref().filter(|c| !c.is_lost())?;
    let key = ctx.device() as *const _ as usize;
    if slot.as_ref().is_none_or(|f| f.key != key) {
        *slot = GpuFinisher::new(ctx);
    }
    slot.as_ref()
        .map(|f| f as &dyn lumen_render::export::GpuFinish)
}

impl lumen_render::export::GpuFinish for GpuFinisher {
    fn finish(&self, job: &lumen_render::export::GpuJob<'_>) -> Option<Vec<u8>> {
        // What the shader cannot take the way the export writes it:
        // anything the pre-core flagged CPU-only, the masks' bands,
        // a picture the range masks sample, a resize (the shader's
        // means are the texture's own texels), halation (its order
        // against the output sharpen is the CPU finish's own), and a
        // geometry the picture was cut by. Past the device's largest
        // texture the picture finishes in tiles (§863), each rendered
        // with a halo the marks around it read, and stitched. The
        // guide rides along cropped per tile (§867), its texels
        // resampled at the crop's fractional offset; the locals are
        // left to the CPU there — their placements normalize by the
        // whole frame's size, which a crop cannot stand in for.
        // Declining is the CPU finish.
        let image = job.image;
        let (w, h) = (image.width as u32, image.height as u32);
        if job.cpu_only
            || job.detail.is_some()
            || job.sampled.is_some()
            || job.reach != 1.0
            || !job.edit.halation.is_off()
            || !job
                .edit
                .geometry
                .is_identity_on(image.width as f32, image.height as f32, None)
        {
            return None;
        }
        let tiled = w > self.most_side || h > self.most_side;
        if tiled && !job.locals.is_empty() {
            return None;
        }
        let edit = job.edit;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let (renderer, guide_on) = &mut *guard;
            renderer.set_detail(None);
            match job.guide {
                Some((guide, _)) if !tiled => {
                    renderer.set_guide(guide);
                    *guide_on = true;
                }
                None if *guide_on => {
                    renderer.set_guide(&lumen_render::finish::Guide::NONE);
                    *guide_on = false;
                }
                // Tiled with a guide: each tile uploads its crop of
                // the plane below (§867).
                _ => {}
            }
            renderer.set_look(job.look);
            renderer.set_output(*job.to_out);
            let (sw, sh) = (job.source.0 as f32, job.source.1 as f32);
            let frame = edit.geometry.frame(sw, sh, None);
            let make_view = || {
                let mut view = lumen_viewport::render::View::with_look(edit);
                view.matrix = edit.geometry.matrix();
                view.persp = edit.geometry.perspective(sw, sh);
                view.plane = edit.geometry.plane_size(sw, sh);
                view.cubic = edit.geometry.resamples();
                view.empty_black = edit.geometry.past_edge;
                // One screen pixel to one source pixel, centred on
                // the picture: the fit the CPU makes at full size.
                view.zoom = 1.0;
                view.center = (sw / 2.0, sh / 2.0);
                view.frame_origin = frame.origin;
                view.frame_size = frame.size;
                // The global white is no preview's: the develop's
                // gains are in the picture, as the CPU finish has no
                // global white either; the locals carry their own
                // (§600).
                view.white = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                view.locals = job.locals.to_vec();
                view.source = job.kind.lifted(edit);
                view.profile_tone = job.global.profile_curve().cloned();
                view.halation = lumen_edit::Halation::default();
                view.warn = lumen_viewport::render::Warn::default();
                view
            };
            if !tiled {
                renderer.upload(&lumen_render::halves::Halves::from_image(image, None));
                let (target, _) = renderer.render(w, h, &make_view());
                let back = renderer.read_back(&target).ok()?;
                let mut out = Vec::with_capacity(w as usize * h as usize * 3);
                for px in back.as_raw().as_chunks::<4>().0 {
                    out.extend_from_slice(&px[..3]);
                }
                return Some(out);
            }
            // In tiles (§863): a tile rendered with a halo past its
            // edges, the halo cropped away from the read-back, so
            // what reads a pixel's neighbors — the wide mean, the
            // output sharpen — reads the true ones. The crop uploads
            // as the whole source stands in the texture (`k` 1, its
            // own size the full size), and the view is stood on the
            // full picture: the centre on the crop's middle, the
            // frame's origin shifted so the source position under a
            // frame position lands on the crop's texel, as
            // `source_of` composes them. What is analytic in the
            // frame's own coordinates — the grain, the vignette —
            // runs on the full frame throughout.
            const HALO: u32 = 16;
            let step = self.most_side.checked_sub(2 * HALO)?;
            if step == 0 {
                return None;
            }
            let mut out = vec![0u8; w as usize * h as usize * 3];
            let mut ty = 0;
            while ty < h {
                let th = step.min(h - ty);
                let mut tx = 0;
                while tx < w {
                    let tw = step.min(w - tx);
                    let cx0 = tx.saturating_sub(HALO);
                    let cy0 = ty.saturating_sub(HALO);
                    let cx1 = (tx + tw + HALO).min(w);
                    let cy1 = (ty + th + HALO).min(h);
                    let (cw, ch) = (cx1 - cx0, cy1 - cy0);
                    let mut data = vec![0.0f32; cw as usize * ch as usize * 3];
                    for row in 0..(ch as usize) {
                        let src = ((cy0 as usize + row) * image.width + cx0 as usize) * 3;
                        let dst = row * cw as usize * 3;
                        data[dst..dst + cw as usize * 3]
                            .copy_from_slice(&image.data[src..src + cw as usize * 3]);
                    }
                    let crop =
                        lumen_core::image::WorkingImage::from_data(cw as usize, ch as usize, data)
                            .ok()?;
                    renderer.upload(&lumen_render::halves::Halves::from_image(&crop, None));
                    if let Some((guide, _)) = job.guide {
                        renderer.set_guide(&crop_guide(guide, cx0, cy0, cw, ch));
                        *guide_on = true;
                    }
                    let mut view = make_view();
                    view.center = (cx0 as f32 + cw as f32 / 2.0, cy0 as f32 + ch as f32 / 2.0);
                    view.frame_origin = (
                        view.plane.0 / 2.0 - cw as f32 / 2.0 - cx0 as f32,
                        view.plane.1 / 2.0 - ch as f32 / 2.0 - cy0 as f32,
                    );
                    let (target, _) = renderer.render(cw, ch, &view);
                    let back = renderer.read_back(&target).ok()?;
                    let raw = back.as_raw();
                    let (ix, iy) = ((tx - cx0) as usize, (ty - cy0) as usize);
                    for row in 0..(th as usize) {
                        let s0 = ((iy + row) * cw as usize + ix) * 4;
                        let d0 = ((ty as usize + row) * w as usize + tx as usize) * 3;
                        for col in 0..(tw as usize) {
                            out[d0 + col * 3..d0 + col * 3 + 3]
                                .copy_from_slice(&raw[s0 + col * 4..s0 + col * 4 + 3]);
                        }
                    }
                    tx += tw;
                }
                ty += th;
            }
            Some(out)
        }))
        .ok()
        .flatten()
    }
}

/// The finish's way to give way (§860): the set's cancel, or a
/// develop or open queued behind the frame, asked between the
/// finish's bands (and once before its device turn). The pending
/// flag is taken as it is asked, as the pick loop takes it.
fn models_give_way<'m>(
    models: &'m WorkerModels<'_>,
) -> impl Fn() -> Option<lumen_render::finish::GaveWay> + 'm {
    let stop = &models.stop;
    let pending = &models.pending;
    move || {
        if stop.is_stopped() {
            Some(lumen_render::finish::GaveWay::Stopped)
        } else if pending.swap(false, std::sync::atomic::Ordering::SeqCst) {
            Some(lumen_render::finish::GaveWay::Deferred)
        } else {
            None
        }
    }
}

/// [`crate::finish::finish_file`], its time in the log.
fn timed_finish(
    image: &WorkingImage,
    edit: &Edit,
    finish: &crate::finish::FinishInput,
    settings: &lumen_render::export::Settings,
    gpu_finish: Option<&dyn lumen_render::export::GpuFinish>,
    give_way: Option<&dyn Fn() -> Option<lumen_render::finish::GaveWay>>,
) -> Result<lumen_render::export::Rendered, String> {
    let started = Instant::now();
    let rendered = crate::finish::finish_file(image, edit, finish, settings, gpu_finish, give_way)
        .map_err(|e| format!("{e:#}"))?;
    tracing::info!(
        "finished {}x{} for the export in {:.2} s",
        rendered.width,
        rendered.height,
        started.elapsed().as_secs_f64()
    );
    Ok(rendered)
}

/// `input` walked under `edit` at `turn` through its stage list for
/// the export, from what `kept` holds, with `models`'s models, its
/// device stages on `gpu` where one is lent (a declined or failed
/// op runs on the CPU, as the viewport's does): the picture before the
/// finish and what the finish reads beside it. Beside them, what of the edit was left out, in
/// [`left_out_of`]'s words and then [`learned_masks`]'. The walk keeps
/// nothing new in `kept` but the patched picture a learned mask beside
/// a Fill is made on.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk_for_export(
    input: crate::walk::Input,
    edit: &Edit,
    turn: u8,
    models: &mut WorkerModels<'_>,
    lenses: Option<&lumen_lens::Database>,
    settings: &lumen_render::export::Settings,
    kept: &mut crate::walk::Kept,
    gpu: &mut Option<lumen_gpu::Context>,
) -> Result<(Arc<WorkingImage>, crate::finish::FinishInput, Vec<String>), String> {
    use crate::stages::{Keep, LEARNED_DENOISER, Purpose, Skip, Stage, Step, Tap, stages};
    use crate::walk::{Buf, ExportHold, plan, walk};

    let started = Instant::now();
    models.edit = edit.clone();
    models.turn = turn;
    models.run_unmade = true;
    models.patient = true;
    models.short = None;
    let purpose = Purpose::Export(Box::new(settings.clone()));
    let facts = input.facts(turn);
    let mut steps = stages(edit, &purpose, &facts, lenses);
    // Nothing is kept for a later walk: each kept point holds a picture
    // the size of the frame, and the stage after it would copy it
    // rather than change it. The patched picture alone stays when a
    // learned mask is made beside a Fill, which it is made on where the
    // Fill meets it; no other patch changes what a mask is made on.
    let on_patched = steps
        .steps
        .iter()
        .any(|s| matches!(s, Step::Tap(Tap::Masks(_))))
        && steps.ops().any(|s| {
            matches!(s, Stage::Retouch(r, ..)
                if r.patches.iter().any(|p| p.method == lumen_edit::retouch::Method::Fill))
        });
    steps.steps.retain(|s| match s {
        Step::Keep(Keep::Patched) => on_patched,
        Step::Keep(_) => false,
        _ => true,
    });
    // The frame's depth, made before the walk where a stage reads it.
    let depth_left_out = models.depth_for_export(&mut steps);
    let plan = plan(&steps, &purpose, gpu.is_some());
    let hold = ExportHold {
        stop: models.stop.clone(),
        pending: models.pending.clone(),
    };
    let walked = walk(&steps, &plan, &input, kept, models, gpu, &hold).map_err(|e| match e {
        // Stopped by its set's cancel: nothing to write, and no failure.
        crate::walk::Stopped::GaveWay(stage) if models.stop.is_stopped() => {
            tracing::info!("the export stopped before or in the {stage}: its set was canceled");
            STOPPED.to_string()
        }
        // Given way to a develop or open queued behind it (§852):
        // nothing to write either, and no failure; the frame goes
        // back to the front of the queue whole.
        crate::walk::Stopped::GaveWay(stage) => {
            tracing::info!("the export gave way before or in the {stage}: a develop is waiting");
            DEFERRED.to_string()
        }
        e => e.to_string(),
    })?;
    drop(input);
    debug_assert!(walked.without.is_empty(), "an export runs its fills");
    // A removal made below its size in a picture an earlier walk kept:
    // said to the worker as one made now is.
    if walked.meta.stepped_down {
        models.step_down();
    }
    // Canceled in its last stage or its masks, after the walk's last
    // check: stopped, whatever it met on the way, so a canceled frame
    // short of the card is never failed and tried again.
    unless_stopped(&models.stop)?;
    // A develop or open sent during the walk's last stages (§852):
    // deferred before the finish, which would hold it for seconds.
    if models
        .pending
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
        return Err(DEFERRED.to_string());
    }
    // A model the card stayed short of fails the item, rather than
    // write a picture without what the edit asks for.
    if let Some(why) = models.short.take() {
        // A removal's said as the window says it; the reason is the
        // log's.
        if let Some((name, need, have)) = models.fills.short.first() {
            tracing::info!("{why}; not written");
            if models.fills.short_ours.contains(name) {
                return Err(crate::ai::editor_holds_words(*need, *have));
            }
            if models.fills.too_large.contains(name) {
                return Err(crate::ai::too_large_words(*need, *have));
            }
            return Err(crate::ai::FillNotHere::Card {
                need: *need,
                have: *have,
            }
            .words());
        }
        return Err(format!("{why}; not written"));
    }
    if let Some(NoLearned::Short(why)) = &walked.meta.stood_in {
        return Err(format!("{why}; not written"));
    }
    let fills = std::mem::take(&mut models.fills);
    let masks = std::mem::take(&mut models.masks);
    let learned = std::mem::replace(&mut models.learned, LearnedReport::Off);
    // The learned denoiser as the worker's develop reports it: what
    // stood in for it, or the mosaic it has no version for.
    let unavailable = steps.skipped.iter().find_map(|(name, why)| match why {
        Skip::Unavailable(why) if *name == LEARNED_DENOISER => Some(*why),
        _ => None,
    });
    for (name, why) in super::develop::stood_down(&steps) {
        tracing::info!("{name} stood down: {why}");
    }
    let learned = match (&walked.meta.stood_in, unavailable) {
        (Some(no), _) => super::develop::stood_in_report(no),
        (None, Some(why)) => LearnedReport::Unavailable(why),
        (None, None) => learned,
    };
    let mut left_out = left_out_words(&learned, walked.meta.gave_way.as_ref(), &fills);
    left_out.extend(super::masks::profile_left_out(edit, facts.is_raw()));
    left_out.extend(super::masks::look_left_out(edit));
    left_out.extend(masks);
    left_out.extend(depth_left_out);
    let mut walked = walked;
    // Neither is read by the finish: the base the masks were made on,
    // and the sharpen's blend, which the viewport alone paints.
    walked.taps.masks = None;
    walked.sharpen_mask = None;
    let mut finish = walked.finish_input();
    finish.camera = facts.camera();
    let Buf::Working(image) = walked.buf else {
        unreachable!("an export's walk ends at a picture in memory")
    };
    // The develop's line, its denoiser and fills in its words.
    super::develop::warn_failed_fills(&fills);
    let parts: Vec<String> = super::develop::learned_part(&learned)
        .into_iter()
        .chain(
            walked
                .seconds
                .iter()
                .map(|(stage, s)| format!("{stage} {s:.2} s")),
        )
        .chain(super::develop::fill_parts(&fills))
        .collect();
    tracing::info!(
        "developed {}x{} for the export: {}, total {:.2} s",
        image.width,
        image.height,
        parts.join(", "),
        started.elapsed().as_secs_f64()
    );
    Ok((image, finish, left_out))
}

/// The file of `rendered`, finished under `edit`, as `written` says:
/// the source's EXIF with its capture times moved by the frame's time
/// shift and `lens` named where the source names none (and, still
/// none, named from its lens specification), and its name
/// and edit as where it came from. Its size and hash, as
/// [`Unwritten::write`] says.
fn write_rendered(
    rendered: &lumen_render::export::Rendered,
    edit: &Edit,
    written: &Written,
    lens: Option<lumen_core::exif::LensName>,
) -> Result<(u64, String), String> {
    let shifted = written.metadata.as_deref().map(|m| {
        let mut m = lumen_core::exif::with_capture_shifted(m, written.time_shift);
        if let Some(lens) = &lens {
            lumen_core::exif::name_lens(&mut m, lens);
        }
        lumen_core::exif::name_lens_from_spec(&mut m);
        m
    });
    let focal_length_35mm = written
        .source
        .as_deref()
        .and_then(lumen_core::decode::focal_length_35mm);
    let origin = lumen_render::export::Origin {
        source_name: written
            .source
            .as_deref()
            .and_then(|s| s.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        edit: Some(edit.to_json()),
        said: written.said.clone(),
        focal_length_35mm,
    };
    let started = Instant::now();
    let mut proof = (0, String::new());
    lumen_render::export::write_seen(
        rendered,
        // The sheet's words in the file's XMP as the frame was made.
        &written.settings.for_edit(edit),
        &written.path,
        shifted.as_ref(),
        &origin,
        |bytes| {
            proof = (bytes.len() as u64, blake3::hash(bytes).to_hex().to_string());
        },
    )
    .map_err(|e| format!("{e:#}"))?;
    tracing::info!(
        "encoded and written in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    Ok(proof)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::exif::LensName;

    /// A frame waiting on the writer holds its pixels and its file
    /// encoded in memory: a 16-bit TIFF twice its pixels' bytes, a PNG
    /// with its packet three times, a JPEG with its packet twice; and it
    /// is priced by the frame it was developed from, not the size it is
    /// written at.
    #[test]
    fn a_frame_on_the_writer_holds_its_pixels_and_its_encoded_file() {
        use lumen_render::export::{Format, Metadata, Pixels, Rendered, Settings};
        let unwritten = |format, metadata, pixels| Unwritten {
            rendered: Rendered {
                width: 100,
                height: 50,
                pixels,
                picture: None,
            },
            edit: Edit::default(),
            written: Written {
                settings: Settings {
                    format,
                    metadata,
                    ..Settings::default()
                },
                path: PathBuf::from("out"),
                source: None,
                metadata: None,
                time_shift: 0,
                said: Default::default(),
            },
            lens: None,
            developed: 61_000_000,
        };
        let eight = || Pixels::Eight(vec![0; 15_000]);
        let tiff = unwritten(
            Format::Tiff,
            Metadata::All,
            Pixels::Sixteen(vec![0; 15_000]),
        );
        assert_eq!(tiff.held(), 2 * 30_000);
        assert_eq!(tiff.developed(), 61_000_000);
        assert_eq!(
            unwritten(Format::Png, Metadata::All, eight()).held(),
            3 * 15_000
        );
        assert_eq!(
            unwritten(Format::Png, Metadata::None, eight()).held(),
            2 * 15_000
        );
        assert_eq!(
            unwritten(Format::Jpeg, Metadata::All, eight()).held(),
            2 * 15_000
        );
        assert_eq!(
            unwritten(Format::Jpeg, Metadata::None, eight()).held(),
            15_000 + 7_500
        );
        assert_eq!(
            unwritten(Format::WebP, Metadata::All, eight()).held(),
            2 * 15_000
        );
    }

    /// An export of a source naming no lens carries the lens picked;
    /// one whose source names its lens carries the source's.
    #[test]
    fn an_export_names_the_lens_picked_where_its_source_names_none() {
        let dir = crate::testing::scratch_dir("export-lens-named");
        let rendered = lumen_render::export::Rendered {
            width: 2,
            height: 1,
            pixels: lumen_render::export::Pixels::Eight(vec![128; 6]),
            picture: None,
        };
        let settings = lumen_render::export::Settings::default();
        let picked = LensName {
            make: Some("Pentax".into()),
            model: "smc PENTAX-FA 35mm F2 AL".into(),
        };
        let written = |source_lens: Option<&str>, name: &str| {
            let mut metadata = lumen_core::decode::RawMetadata {
                make: "Pentax".into(),
                model: "K-1".into(),
                ..Default::default()
            };
            metadata.exif.lens_model = source_lens.map(String::from);
            let path = dir.join(name);
            write_rendered(
                &rendered,
                &Edit::default(),
                &Written {
                    settings: settings.clone(),
                    path: path.clone(),
                    source: None,
                    metadata: Some(Arc::new(metadata)),
                    time_shift: 0,
                    said: Default::default(),
                },
                Some(picked.clone()),
            )
            .unwrap();
            let back = lumen_core::picture::decode_picture_path(&path).unwrap();
            (back.shot.lens_make, back.shot.lens_model)
        };
        assert_eq!(
            written(None, "none.jpg"),
            (
                Some("Pentax".into()),
                Some("smc PENTAX-FA 35mm F2 AL".into())
            )
        );
        assert_eq!(
            written(Some("Own 50mm"), "own.jpg"),
            (None, Some("Own 50mm".into()))
        );
        crate::testing::remove_dir_retry(&dir);
    }
}
