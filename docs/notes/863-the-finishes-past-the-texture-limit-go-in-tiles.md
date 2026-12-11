# §863. The finishes past the texture limit go in tiles

After §858.

§854's finisher declined any picture larger than the device's
largest texture side, and §858 left that as the remainder: tiles
past the limit. It lands here, in the engine's finisher only; the
render crate's hook and the CPU finish are untouched.

A picture past the limit finishes tile by tile. Each tile is
rendered with a sixteen-pixel halo past its edges — past the wide
mean's reach (eight pixels: two taps at a step of four) and the
output sharpen's taps together — and the halo is cropped away from
the read-back, so what reads a pixel's neighbours reads the true
ones and every seam lands within the parity bracket of the CPU's
whole (§854: three levels in eight bits). The crop uploads as the
source, standing in the texture at one texel to one source pixel
(`k` 1: its own size is the full size the draw reads it as), and
the view is stood on the full picture: the centre on the crop's
middle, the frame's origin shifted by the crop's place so that the
source position under a frame position lands on the crop's texel,
as `source_of` composes them. What is analytic in the frame's own
coordinates — the grain's field, the vignette — runs on the full
frame throughout, continuous across the seams by construction.

Two things a crop cannot stand in for stay on the CPU past the
limit: the guide plane, sampled in the whole frame's source
coordinates, and the locals, placed in them. A tiled job that
carries either declines whole, as every decline is the CPU finish.
Everything else the finisher already declined — halation, a
resize, a sampled picture, the pre-core's CPU-only flags — still
declines first.

The proof extends the §854 parity case: the device's largest side
stood in at forty-eight on a sixty-four-pixel picture whose edit
sharpens its output, grains it and vignettes it, so the seams
cross all three; device and CPU within three levels everywhere.
