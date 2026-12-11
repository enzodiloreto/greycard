//! A demosaic band's interleaved result split into a picture's
//! planes (§866): the demosaic leaves its result in a storage
//! buffer, and where profiled denoise follows it there the result
//! goes to the planes as it was computed, band by band, instead of
//! coming back to the host to go up again tile by tile.

struct SplitParams {
    // The band's width and the interior rows it holds.
    size: vec2<u32>,
    // The rgb buffer's first row of the interior.
    src_row: u32,
    // The plane row that row lands on.
    dst_y0: u32,
}

@group(0) @binding(0) var<uniform> sp: SplitParams;
@group(0) @binding(1) var<storage, read> rgb: array<f32>;
@group(0) @binding(2) var dst: texture_storage_2d_array<r32float, write>;

@compute @workgroup_size(16, 16)
fn split_planes(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= sp.size.x || id.y >= sp.size.y) {
        return;
    }
    let base = ((sp.src_row + id.y) * sp.size.x + id.x) * 3u;
    let at = vec2<i32>(i32(id.x), i32(sp.dst_y0 + id.y));
    textureStore(dst, at, 0, vec4<f32>(rgb[base], 0.0, 0.0, 0.0));
    textureStore(dst, at, 1, vec4<f32>(rgb[base + 1u], 0.0, 0.0, 0.0));
    textureStore(dst, at, 2, vec4<f32>(rgb[base + 2u], 0.0, 0.0, 0.0));
}
