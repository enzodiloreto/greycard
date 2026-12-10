// Box-average an Rgba16Float viewport texture by an integer factor each way
// on the GPU before readback, cutting PCIe transfer by factor^2 (16x-36x)
// while matching `lumen_render::reduce::reduce_halves`.

struct Params {
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
    factor: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> out: array<f32>;
@group(0) @binding(2) var<uniform> p: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.out_w || id.y >= p.out_h) {
        return;
    }
    let x0 = id.x * p.factor;
    let y0 = id.y * p.factor;
    let x1 = min(x0 + p.factor, p.src_w);
    let y1 = min(y0 + p.factor, p.src_h);
    var sum = vec3<f32>(0.0);
    for (var y = y0; y < y1; y = y + 1u) {
        for (var x = x0; x < x1; x = x + 1u) {
            sum = sum + textureLoad(src, vec2<i32>(i32(x), i32(y)), 0).rgb;
        }
    }
    let n = f32((x1 - x0) * (y1 - y0));
    let avg = sum / n;
    let base = (id.y * p.out_w + id.x) * 3u;
    out[base] = avg.r;
    out[base + 1u] = avg.g;
    out[base + 2u] = avg.b;
}
