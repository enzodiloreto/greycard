# §856. Grain is a field, melted by the footprint

After §855.

The grain was a sparse field of round signed bumps — a few
crystals to a cell, the same bump added to every channel — and
it showed: excess kurtosis 1.8 to 5.8 against film's 0.1 to
0.6, channels correlated at 0.93 to 0.99 against film's 0.17
to 0.64, and point-sampled below 1:1, so at 25% zoom it kept
2.8 times the strength averaging gives and turned to pixel
noise (the 2026-11-29 measurements, roadmap). It is now a
field: five octaves of value noise around the Size cell,
weighted by kind — Cubic coarse, Tabular fine — in three
layers sharing a common part, correlated at 0.45 and 0.25
respectively where the old field shared everything. Each
octave is attenuated by the pixel's footprint,
σ²/(σ²+p²/12) per axis, the closed form for a Gaussian
covariance averaged over a square pixel, so the grain melts
as the picture shrinks instead of aliasing; the CPU takes the
fitted width, the shader takes zoom times frame width, and
they agree. Roughness now tilts the spectrum (even) or
amplitude-modulates it by a slow field (clumped), renormalized
either way so the energy at every setting is the default's;
its final meaning among the controls is a later stage's.

Every edit with grain changes — a process step, as the
roadmap said — and the vignette scene's hash was taken again
for the new bytes. What remains of grain, per the roadmap:
the tone weight, still flooring at 55% of peak where film
falls to 20 to 40%, and the mean-preserving level cut in a
virtual negative's coverage; then the shared core with
Spektrafilm. What is measured now: raw kurtosis 2.9 to 3.5
across roughness and kind, channel correlation the layers'
own ρ, and the footprint melting the grain at small sizes
where before it hardened into pixel noise.
