# §857. Colors picked in the picture, shifted where they lie

After §856.

Point color is the mixer's eight bands made personal: a
color picked from the picture with the dropper, then shifted
in hue, saturation and luminance, with the reach of the shift
set on each of the three axes — how wide a hue, how saturated,
how bright — and several points on one frame, each its own
skin tone or sky without its neighbors. A point's weight is
the product of three smooth falloffs from its center, times
the mixer's own confidence in a hue at that chroma, so grey
is never taken for a color; the shifts it accumulates are
applied in Oklab exactly as the mixer's are — scale the
a/b vector, then rotate it, never rebuild it from cos and
sin — interleaved with the mixer pass on the CPU and after
it in the shader, which is its own round trip. The pass
stands outside the mixer's runtime gate on both sides: a
picture whose only color work is its points must still run
it, and the shader's gate is by feature, the CPU's by list.

It is a section like the others: a feature level (22) and a
sparse element rule of its own, a preset section carried
whole and blended point for point at a preset's amount, in
Match Previous and in sync. The panel section works on the
selected point — pick, then Previous/Next/Take away and six
sliders — the same scalar pattern as a mixer band. Not yet:
the reach shown as a mask while it is set, points inside a
mask, and the section's header reset; those stay on the
roadmap.
