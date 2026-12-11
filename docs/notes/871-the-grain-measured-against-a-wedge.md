# §871. The grain measured against a wedge

After §870. §861 left the grain's tone curve and the Amount's
absolute scale chosen rather than measured: the weight's floor at
30% of peak within the film's measured 20–40% band, the peak at
0.6, the scale at 0.12. This is the harness that measures them
when the scans exist; the constants themselves do not move yet,
because the captures of 2026-11-29 are not on this machine.

`measure_patch` reads a flat patch of a developed scan: its
level (the Rec. 709 luma of the channel means), each channel's
spread about its own mean, the luma's kurtosis against the
Gaussian's 3, and how far the channels' deviations move together
— film grain is partly correlated across dyes (§856), scanner
noise is not, so the correlation separates them in the report.
`calibrate` lays the patches of a wedge against §856's law:
each spread is corrected for the scanner's own noise in
quadrature, divided by the peak patch's, and compared with the
law's weight at that level, cut and all. The peak is the level
of the widest patch; the floor is the law's floor scaled by how
far the end patches sit from it, clamped inside the plausible
band. The assumptions are the wedge's own: neutral patches at
one pitch, the scanner's spread known or none.

The report is driven by `grain_calibrate` (lumen-render,
`cargo run --release -p lumen-render --example grain_calibrate --
SCAN x,y,w,h …`): it prints the table — level, spreads, measured
against law, kurtosis, channel correlation — and two
suggestions. The floor and peak come from `calibrate`. The
scale comes from simulating the grain itself over the peak
patch at the scan's pitch and footprint: what spread the field
makes there against what the film made is the factor the
Amount's scale is multiplied by. Correlated samples make the
factor's error wider than the patch count suggests; the
simulation and its caveats are printed with it.

Three tests hold the harness: a planted patch measures back
its level and spread; a synthetic wedge planted at a 20% floor
is recovered (peak at 0.6, floor within the recovered band);
and a wedge planted as the law itself reads back as the law,
ratios at one. On a synthetic wedge through the example, the
20% floor came back suggested at 0.227 and the scale at 0.107
against the present 0.12 — the machinery recovers planted
answers end to end, which is all that can be claimed until a
real wedge is scanned.

When a wedge is scanned, the suggested floor, peak and scale
replace `GRAIN_FLOOR`, `GRAIN_PEAK` and `GRAIN_SCALE` in
`lumen-edit`'s grain and at the matching constants in the
viewport shader, which since §856 carries the same law.
