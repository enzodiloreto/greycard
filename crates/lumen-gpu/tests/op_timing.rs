//! The ops that move a whole frame to and from the device, timed at
//! 40 MP on made-up frames, best of three (the note
//! §831). A
//! measurement, run by hand:
//!
//!     cargo test --release -p lumen-gpu --test op_timing -- --ignored --nocapture

use lumen_core::develop::ca::CaOptions;
use lumen_core::develop::defringe::DefringeOptions;
use lumen_core::develop::denoise::DenoiseOptions;
use lumen_core::develop::local_contrast::LocalContrastOptions;
use lumen_core::develop::noise::NoiseModel;
use lumen_core::develop::sharpen::SharpenOptions;
use lumen_core::image::WorkingImage;
use lumen_core::raw::CfaPattern;
use lumen_gpu::{Context, DenoiseTerms};

fn best(name: &str, mut f: impl FnMut()) {
    f();
    let mut b = f64::MAX;
    for _ in 0..3 {
        let t = std::time::Instant::now();
        f();
        b = b.min(t.elapsed().as_secs_f64());
    }
    eprintln!("{name}: {:.0} ms", b * 1e3);
}

#[test]
#[ignore = "a measurement: run by hand"]
fn op_timing() {
    let ctx = Context::own().unwrap();
    let (w, h) = (7728usize, 5152usize);
    let mosaic: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            0.2 + 0.3 * (((x / 7) ^ (y / 5)) & 1) as f32 + 0.001 * (i % 97) as f32
        })
        .collect();
    let rgb: Vec<f32> = (0..w * h * 3)
        .map(|i| 0.1 + 0.6 * ((i * 2_654_435_761) % 1000) as f32 / 1000.0)
        .collect();
    let image = WorkingImage::from_data(w, h, rgb.clone()).unwrap();
    best("CA Bayer", || {
        ctx.correct_ca(&mosaic, w, h, &CfaPattern::rggb(), &CaOptions::default())
            .unwrap();
    });
    best("CA X-Trans", || {
        ctx.correct_ca(&mosaic, w, h, &CfaPattern::xtrans(), &CaOptions::default())
            .unwrap();
    });
    best("defringe", || {
        ctx.defringe(&image, &DefringeOptions::default()).unwrap();
    });
    let model = NoiseModel {
        a: [4e-4, 3e-4, 6e-4],
        b: [2e-5, 1.5e-5, 3e-5],
    };
    best("denoise", || {
        let mut v = rgb.clone();
        ctx.denoise_profiled(
            &mut v,
            w,
            h,
            &model,
            &DenoiseOptions::default(),
            &DenoiseTerms::default(),
        )
        .unwrap();
    });
    best("sharpen_image", || {
        let mut i = image.clone();
        ctx.sharpen_image(&mut i, &SharpenOptions::default(), None, 1.0)
            .unwrap();
    });
    best("local_contrast_image", || {
        let mut i = image.clone();
        let o = LocalContrastOptions {
            clarity: 0.5,
            ..Default::default()
        };
        ctx.local_contrast_image(&mut i, &o, 1.0).unwrap();
    });
    best("upload", || {
        ctx.upload(&image).unwrap();
        let _ = ctx
            .device()
            .poll(lumen_gpu::wgpu::PollType::wait_indefinitely());
    });
}
