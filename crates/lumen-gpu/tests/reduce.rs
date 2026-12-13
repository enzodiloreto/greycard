//! Parity test for `Context::reduce_viewport_texture` against CPU box averaging
//! of RGBA16Float texels.

use half::f16;
use lumen_gpu::Context;

fn gpu() -> Option<Context> {
    match Context::own() {
        Ok(ctx) => Some(ctx),
        Err(e) if std::env::var_os("LUMEN_REQUIRE_GPU").is_some() => {
            panic!("LUMEN_REQUIRE_GPU is set, but Context::own failed: {e}");
        }
        Err(_) => None,
    }
}

#[test]
fn gpu_reduce_matches_cpu_box_average() {
    let Some(ctx) = gpu() else { return };
    for &(w, h, factor) in &[(64u32, 48u32, 2u32), (73, 55, 4), (97, 61, 6)] {
        let mut texels = Vec::with_capacity((w * h * 4) as usize);
        let mut f32_rgb = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                let r = f16::from_f32(((x * 7 + y * 13) % 251) as f32 / 250.0);
                let g = f16::from_f32(((x * 11 + y * 5) % 241) as f32 / 240.0);
                let b = f16::from_f32(((x * 3 + y * 17) % 239) as f32 / 238.0);
                texels.extend_from_slice(&[r.to_bits(), g.to_bits(), b.to_bits(), 0]);
                f32_rgb.extend_from_slice(&[r.to_f32(), g.to_f32(), b.to_f32()]);
            }
        }
        let tex = ctx.viewport_texture(w, h).unwrap();
        ctx.queue().write_texture(
            lumen_gpu::wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: lumen_gpu::wgpu::Origin3d::ZERO,
                aspect: lumen_gpu::wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&texels),
            lumen_gpu::wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 8),
                rows_per_image: Some(h),
            },
            lumen_gpu::wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let got = ctx.reduce_viewport_texture(&tex, factor).unwrap();
        let (ow, oh) = ((w / factor) as usize, (h / factor) as usize);
        assert_eq!((got.width, got.height), (ow, oh));
        let mut worst = 0.0f32;
        for oy in 0..oh {
            for ox in 0..ow {
                let mut sum = [0.0f32; 3];
                for dy in 0..factor as usize {
                    for dx in 0..factor as usize {
                        let sx = ox * factor as usize + dx;
                        let sy = oy * factor as usize + dy;
                        let s = (sy * w as usize + sx) * 3;
                        for c in 0..3 {
                            sum[c] += f32_rgb[s + c];
                        }
                    }
                }
                let n = (factor * factor) as f32;
                let d = (oy * ow + ox) * 3;
                for c in 0..3 {
                    worst = worst.max((got.data[d + c] - sum[c] / n).abs());
                }
            }
        }
        assert!(
            worst < 1e-5,
            "({w}x{h}, factor={factor}): worst diff {worst}"
        );
    }
}
