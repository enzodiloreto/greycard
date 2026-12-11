# §867. Output sharpen before halation, and the guide in the tiles

After §866.

Two GPU-finish remainders from §854/§858/§863 close here, and one
honest deferral is recorded.

The halation pass's own documentation has always said where it
runs: right after the look table (and the output sharpen, if
active) and before grain and the output encoding. The CPU finish
never did that. Its halation branch computed the whole frame,
halated it, encoded it and returned — before the output-sharpen
match below it — so switching halation on silently switched the
output sharpen off. The banded finish now computes the sharpen
plan before its display pass, records the plan's per-pixel amounts
as it goes (placeholder rows when the plan is unshared, so the
loops line up), runs `sharpen_plan_rows` over the halation input,
and only then applies the halation and encodes, in the documented
order. A step-edge test holds all four combinations apart:
sharpen still darkens its side under halation, and the glow still
sits over it. No kept render-gate edit combines the two, so no
golden moved. The GPU finish still declines halation outright
(§854); this is the CPU order made true, and the viewport's
encoded-space halation pass remains the approximation it was
(§600).

The tiled finish (§863) declined any frame whose guide plane was
read, because the shader samples the guide by source position and
a tile's positions are its crop's. Each tile now uploads its own
crop of the plane instead: the texels resampled bilinearly at the
crop's fractional texel offset (`crop_origin / scale`), the plane's
`scale` kept, so the shader's `pos / scale` reads the same field
the whole-plane upload reads. The resample is exact where the
shader's edge clamp is not, and that half-texel sits inside the
tile's halo, which the stitch discards. Tiled exports decline only
for locals now. The parity test stands in a small device and a
guided edit (highlights and shadows shifted, the guide plane made
from the picture) and holds the tiled device within 3 of the CPU,
with the guide shown to act.

Deferred, with reasons. 16-bit GPU finish needs the viewport's
target pipelines and read-back parameterized by format — today
`Rgba8Unorm` is a compile-time constant through the draw path —
and 16-bit parity against the f32 CPU has no agreed tolerance
(§607 puts the worst pixel near 1016 of 65535). That refactor
risks the hot viewport path for the one export form that stays
CPU; it waits. A mask's past the texture limit still declines:
locals sample by whole-frame normalized coordinates, and a
cropped raster resamples inexactly (the integer crop against the
fractional texel ratio stretches by up to half a texel at a
tile's far edge, enough to move a sharp brush edge past the
parity bound).
