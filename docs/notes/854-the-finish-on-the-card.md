# §854. The finish on the card

After §853.

An export's finish was the CPU's alone (§761: finish and encode
about a third of a batch, the card idle), and the shader finish
could not simply be pointed at an export (§852): it renders
8-bit where TIFF needs 16, its halation runs encoded at half
size, it neither dithers nor makes grey, and its geometry is
sampled where the export's is exact (§221). It still is none of
those things. What changed is the shape of the reuse: the
export finish is split where it was always split in practice —
everything to the encoded picture stays CPU (the geometry, the
Lanczos fit, the sheet's own sharpening, the locals, the look
table's selection among curves) — and only that last banded
pass, pixels already fitted, may run on the card, through a
hook the render crate owns and the engine fills with a
renderer cached on the lent device.

The card takes a frame only whole and plain: full size (the
shader's means are fixed taps of the texture; a resized export's
`reach` scaling has no counterpart), unturned geometry, halation
off, no sampled or detail planes or past-edge shares in play,
8-bit sRGB output with no dither, inside the device's texture
limit. Declined at any point — no device, a lost one, a panic
caught at the boundary — the frame finishes on the CPU exactly
as before, so the fallback is not a second implementation to
keep honest but the one that was always there. The price is
§762's guarantee, narrowed: a GPU-finished JPEG is within the
8-bit bracket of its CPU twin (the device test holds it to
three steps a channel, and caught the finisher sampling from
the picture's corner until its centre was the picture's centre
in source pixels), but it is not byte-identical, where a CPU
finish still is. Sixteen-bit, grey, dithered and resized
exports, and every headless run without a device, keep the old
bytes.
