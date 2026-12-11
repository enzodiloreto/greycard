// Optical highlight halation on the GPU: two-pass separable Gaussian blur of
// bright highlights tinted red-orange and additively blended in linear light.
// Mirrors `lumen-render/src/halation.rs`.

struct HalationParams {
    size: vec2<u32>,
    radius: u32,
    _pad: u32,
    amount: f32,
    threshold: f32,
    inv2s2: f32,
    norm: f32,
}

@group(0) @binding(0) var<uniform> hp: HalationParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var horiz_out: texture_storage_2d<r32float, write>;

const LUMA_SRGB: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);
const TINT: vec3<f32> = vec3<f32>(1.0, 0.16, 0.02);

fn srgb_to_lin(v: f32) -> f32 {
    if (v <= 0.04045) {
        return v / 12.92;
    }
    return pow((v + 0.055) / 1.055, 2.4);
}

fn lin_to_srgb(v: f32) -> f32 {
    let c = clamp(v, 0.0, 1.0);
    if (c <= 0.0031308) {
        return 12.92 * c;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

fn srgb3_to_lin(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin(c.x), srgb_to_lin(c.y), srgb_to_lin(c.z));
}

fn lin3_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb(c.x), lin_to_srgb(c.y), lin_to_srgb(c.z));
}

fn excess_at(x: i32, y: i32) -> f32 {
    let cx = clamp(x, 0, i32(hp.size.x) - 1);
    let cy = clamp(y, 0, i32(hp.size.y) - 1);
    let rgb = srgb3_to_lin(textureLoad(src_tex, vec2<i32>(cx, cy), 0).rgb);
    let lum = dot(LUMA_SRGB, rgb);
    let span = max(1.0 - hp.threshold, 1e-4);
    return clamp((lum - hp.threshold) / span, 0.0, 2.0);
}

@compute @workgroup_size(16, 16)
fn horiz(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= hp.size.x || gid.y >= hp.size.y) {
        return;
    }
    let ix = i32(gid.x);
    let iy = i32(gid.y);
    var acc = excess_at(ix, iy);
    let r = i32(hp.radius);
    for (var d: i32 = 1; d <= r; d = d + 1) {
        let wt = exp(hp.inv2s2 * f32(d * d));
        acc += wt * (excess_at(ix - d, iy) + excess_at(ix + d, iy));
    }
    textureStore(horiz_out, vec2<i32>(ix, iy), vec4<f32>(acc * hp.norm, 0.0, 0.0, 0.0));
}

@group(0) @binding(1) var blend_src: texture_2d<f32>;
@group(0) @binding(2) var horiz_in: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, -y, 0.0, 1.0);
}

@fragment
fn fs_blend(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let ix = clamp(i32(pos.x), 0, i32(hp.size.x) - 1);
    let iy = clamp(i32(pos.y), 0, i32(hp.size.y) - 1);
    let max_y = i32(hp.size.y) - 1;
    var acc = textureLoad(horiz_in, vec2<i32>(ix, iy), 0).r;
    let r = i32(hp.radius);
    for (var d: i32 = 1; d <= r; d = d + 1) {
        let wt = exp(hp.inv2s2 * f32(d * d));
        let yt = clamp(iy - d, 0, max_y);
        let yb = clamp(iy + d, 0, max_y);
        acc += wt * (
            textureLoad(horiz_in, vec2<i32>(ix, yt), 0).r
            + textureLoad(horiz_in, vec2<i32>(ix, yb), 0).r
        );
    }
    let glow = acc * hp.norm * hp.amount;
    let base = textureLoad(blend_src, vec2<i32>(ix, iy), 0);
    let lin = srgb3_to_lin(base.rgb) + glow * TINT;
    return vec4<f32>(lin3_to_srgb(lin), base.a);
}
