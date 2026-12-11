// Optical highlight halation on the GPU: half-resolution separable Gaussian
// blur of bright highlights tinted red-orange and additively blended in linear
// light (4× less ALU & memory bandwidth on iGPUs with smooth optical bloom).

struct HalationParams {
    size: vec2<u32>,      // full target size
    half_size: vec2<u32>, // 0.5x blur buffer size
    radius: u32,          // half-res Gaussian tap radius
    _pad: u32,
    amount: f32,
    threshold: f32,
    inv2s2: f32,
    norm: f32,
    _pad2: vec2<f32>,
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

fn excess_full(x: i32, y: i32) -> f32 {
    let cx = clamp(x, 0, i32(hp.size.x) - 1);
    let cy = clamp(y, 0, i32(hp.size.y) - 1);
    let rgb = srgb3_to_lin(textureLoad(src_tex, vec2<i32>(cx, cy), 0).rgb);
    let lum = dot(LUMA_SRGB, rgb);
    let span = max(1.0 - hp.threshold, 1e-4);
    return clamp((lum - hp.threshold) / span, 0.0, 2.0);
}

// 2x2 box average of highlight excess at half-res texel (hx, hy).
fn excess_half(hx: i32, hy: i32) -> f32 {
    let cx = clamp(hx, 0, i32(hp.half_size.x) - 1) * 2;
    let cy = clamp(hy, 0, i32(hp.half_size.y) - 1) * 2;
    return 0.25 * (
        excess_full(cx, cy)
        + excess_full(cx + 1, cy)
        + excess_full(cx, cy + 1)
        + excess_full(cx + 1, cy + 1)
    );
}

@compute @workgroup_size(16, 16)
fn horiz(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= hp.half_size.x || gid.y >= hp.half_size.y) {
        return;
    }
    let hx = i32(gid.x);
    let hy = i32(gid.y);
    var acc = excess_half(hx, hy);
    let r = i32(hp.radius);
    for (var d: i32 = 1; d <= r; d = d + 1) {
        let wt = exp(hp.inv2s2 * f32(d * d));
        acc += wt * (excess_half(hx - d, hy) + excess_half(hx + d, hy));
    }
    textureStore(horiz_out, vec2<i32>(hx, hy), vec4<f32>(acc * hp.norm, 0.0, 0.0, 0.0));
}

@group(0) @binding(1) var blend_src: texture_2d<f32>;
@group(0) @binding(2) var horiz_in: texture_2d<f32>;

fn horiz_at(x: i32, y: i32) -> f32 {
    let cx = clamp(x, 0, i32(hp.half_size.x) - 1);
    let cy = clamp(y, 0, i32(hp.half_size.y) - 1);
    return textureLoad(horiz_in, vec2<i32>(cx, cy), 0).r;
}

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
    // Bilinear coordinate in half-res space.
    let fx = pos.x * 0.5 - 0.5;
    let fy = pos.y * 0.5 - 0.5;
    let hx0 = i32(floor(fx));
    let hy0 = i32(floor(fy));
    let tx = fx - f32(hx0);
    let ty = fy - f32(hy0);
    let r = i32(hp.radius);
    var acc = mix(
        mix(horiz_at(hx0, hy0), horiz_at(hx0 + 1, hy0), tx),
        mix(horiz_at(hx0, hy0 + 1), horiz_at(hx0 + 1, hy0 + 1), tx),
        ty,
    );
    for (var d: i32 = 1; d <= r; d = d + 1) {
        let wt = exp(hp.inv2s2 * f32(d * d));
        let top = mix(horiz_at(hx0, hy0 - d), horiz_at(hx0 + 1, hy0 - d), tx);
        let bot = mix(horiz_at(hx0, hy0 + d), horiz_at(hx0 + 1, hy0 + d), tx);
        let top1 = mix(horiz_at(hx0, hy0 + 1 - d), horiz_at(hx0 + 1, hy0 + 1 - d), tx);
        let bot1 = mix(horiz_at(hx0, hy0 + 1 + d), horiz_at(hx0 + 1, hy0 + 1 + d), tx);
        acc += wt * (mix(top, top1, ty) + mix(bot, bot1, ty));
    }
    let glow = acc * hp.norm * hp.amount;
    let base = textureLoad(blend_src, vec2<i32>(ix, iy), 0);
    let lin = srgb3_to_lin(base.rgb) + glow * TINT;
    return vec4<f32>(lin3_to_srgb(lin), base.a);
}
