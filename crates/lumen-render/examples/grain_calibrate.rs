//! Measure film grain's tone law off a scan (§871): a neutral step
//! wedge or bracketed grey cards in one frame, each patch clipped
//! from the command line.
//!
//! ```text
//! cargo run --release -p lumen-render --example grain_calibrate -- \
//!     SCAN.tif 100,100,400,400 600,100,400,400 ...
//! ```
//!
//! Options: `--shrink F` (inset each patch by this fraction of its
//! width and height per side, default 0.2, keeping clear of patch
//! edges), `--scanner S` (the scanner-alone spread, subtracted in
//! quadrature), `--size S` (the grain Size the scale suggestion is
//! for, default 0.5), `--kind cubic|tabular` (default cubic).
//!
//! Prints each patch's level and spread against the law now in
//! `Grain::weight` (shape, law, ratio), the floor the ends imply,
//! and a suggested `GRAIN_SCALE` from simulating the field at the
//! peak patch's level and pitch. Nothing is changed in the tree:
//! the constants move by hand, in `grain.rs` and the shader alike,
//! once a real scan has said what they should be.

use lumen_edit::grain::{GRAIN_SCALE, Grain, Kind, calibrate, measure_patch};

fn usage() -> ! {
    eprintln!(
        "usage: grain_calibrate SCAN x,y,w,h [x,y,w,h ...] \
         [--shrink F] [--scanner S] [--size S] [--kind cubic|tabular]"
    );
    std::process::exit(2);
}

fn main() {
    let mut shrink = 0.2f32;
    let mut scanner = 0.0f32;
    let mut size = 0.5f32;
    let mut kind = Kind::Cubic;
    let mut patches: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut scan: Option<String> = None;
    let mut args = std::env::args().skip(1).peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--shrink" | "--scanner" | "--size" | "--kind" => {
                let v = args.next().unwrap_or_else(|| usage());
                match a.as_str() {
                    "--shrink" => shrink = v.parse().unwrap_or_else(|_| usage()),
                    "--scanner" => scanner = v.parse().unwrap_or_else(|_| usage()),
                    "--size" => size = v.parse().unwrap_or_else(|_| usage()),
                    _ => {
                        kind = match v.as_str() {
                            "cubic" => Kind::Cubic,
                            "tabular" => Kind::Tabular,
                            _ => usage(),
                        }
                    }
                }
            }
            "-h" | "--help" => usage(),
            _ if scan.is_none() => scan = Some(a),
            _ => {
                let mut it = a.split(',').map(|v| v.parse::<f32>());
                let rect = (it.next(), it.next(), it.next(), it.next());
                let rect = match rect {
                    (Some(Ok(x)), Some(Ok(y)), Some(Ok(w)), Some(Ok(h))) => (x, y, w, h),
                    _ => usage(),
                };
                patches.push(rect);
            }
        }
    }
    let Some(scan) = scan else { usage() };
    if patches.is_empty() {
        usage();
    }

    let img = image::ImageReader::open(&scan)
        .unwrap_or_else(|e| fail(&format!("{scan}: {e}")))
        .decode()
        .unwrap_or_else(|e| fail(&format!("{scan}: {e}")))
        .to_rgb32f();
    let (iw, ih) = (img.width() as f32, img.height() as f32);

    // Each patch inset, sampled, and measured.
    let mut stats = Vec::new();
    let mut rects = Vec::new();
    for (x, y, w, h) in &patches {
        let (x0, y0) = (x + shrink * w, y + shrink * h);
        let (x1, y1) = (x + (1.0 - shrink) * w, y + (1.0 - shrink) * h);
        let (xa, ya) = (x0.max(0.0) as u32, y0.max(0.0) as u32);
        let (xb, yb) = ((x1.min(iw)) as u32, (y1.min(ih)) as u32);
        if xb <= xa || yb <= ya {
            eprintln!("patch {x},{y},{w},{h}: empty after shrinking, skipped");
            continue;
        }
        rects.push((xa, ya, xb, yb));
        let mut pixels = Vec::with_capacity(((xb - xa) * (yb - ya)) as usize);
        for yy in ya..yb {
            for xx in xa..xb {
                pixels.push(img.get_pixel(xx, yy).0);
            }
        }
        stats.push(measure_patch(&pixels));
    }
    if stats.is_empty() {
        fail("no patch survived");
    }

    let cal = calibrate(&stats, scanner);
    println!(
        "{scan} {}x{}: {} patch(es), shrink {shrink}, scanner {scanner}",
        img.width(),
        img.height(),
        stats.len()
    );
    println!(
        "level  sigma R     sigma G     sigma B    measured   shape    law    ratio  kurtosis  channels"
    );
    for (st, row) in stats.iter().zip(&cal.rows) {
        println!(
            "{:.3}  {:.4}     {:.4}     {:.4}    {:.4}    {:.3}   {:.3}   {:.3}   {:.2}     {:.2}",
            row.level,
            st.sigma[0],
            st.sigma[1],
            st.sigma[2],
            row.measured,
            row.shape,
            row.law,
            row.ratio,
            st.kurtosis,
            st.channels
        );
    }
    println!("peak level {:.3}", cal.peak);
    println!(
        "suggested GRAIN_FLOOR {:.3} (the law's ends against the measured ends)",
        cal.floor
    );

    // The scale, from the peak patch: simulate the field at
    // Amount 1 and this Size over the same pixels at the scan's
    // own pitch, and compare spreads.
    let Some(peak_row) = cal.rows.iter().max_by(|a, b| {
        a.measured
            .partial_cmp(&b.measured)
            .unwrap_or(std::cmp::Ordering::Equal)
    }) else {
        return;
    };
    let peak_at = cal.rows.iter().position(|r| r.level == peak_row.level);
    let Some((xa, ya, xb, yb)) = peak_at.map(|i| rects[i]) else {
        return;
    };
    let g = Grain {
        amount: 1.0,
        size,
        kind,
        ..Grain::default()
    };
    let sim: Vec<[f32; 3]> = (ya..yb)
        .flat_map(|yy| {
            (xa..xb).map(move |xx| {
                let noise = g.at_footprint(
                    (xx as f32 + 0.5) / iw,
                    (yy as f32 + 0.5) / ih,
                    iw / ih,
                    1000.0 / iw,
                );
                Grain::apply(noise, [peak_row.level; 3])
            })
        })
        .collect();
    let sim_spread = measure_patch(&sim).spread();
    if sim_spread > 0.0 && peak_row.measured > 0.0 {
        let factor = peak_row.measured / sim_spread;
        println!(
            "at the peak (level {:.3}): measured spread {:.4}, the field at Size {size} ({}) {:.4}",
            peak_row.level,
            peak_row.measured,
            kind.name(),
            sim_spread
        );
        println!(
            "suggested GRAIN_SCALE {:.4} (now {GRAIN_SCALE}, x{factor:.2})",
            GRAIN_SCALE * factor
        );
        println!(
            "caveats: the field's spread is estimated at the scan's pitch (samples \
             correlate, so the figure is softer than the patch count suggests), and \
             the simulation is at the peak patch's neutral level only."
        );
    }
}

fn fail(why: &str) -> ! {
    eprintln!("grain_calibrate: {why}");
    std::process::exit(1);
}
