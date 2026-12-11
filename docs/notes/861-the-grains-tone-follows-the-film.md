# §861. The grain's tone follows the film

After §860. The tone stage is the second slice of the grain
rebuild (§856 landed the field and the footprint): the 2026-11-29
measurements found our tone weight flooring at 55% of its peak
where film falls to 20 to 40%, and a grain that is a plain add on
the encoded value sags the level inwards near the rails, because
the swing clips on one side only.

The floor is now 30% (`GRAIN_FLOOR`), inside the film band. The
peak and the curve's shape are unchanged, so the Amount's meaning
at the midtones — where §856 tuned the field's energy — holds;
only the shadows' and highlights' ends quieten, as film's do.

The level cut works in coverage, the virtual negative's variable:
coverage is one minus the encoded value, per channel, and the
swing's gain is `0.65 + 0.35·4·cov·(1−cov)` — exactly 1 at
mid-grey, falling to 0.65 at either rail. A zero-mean noise
scaled by a gain shorter at the rails clips less on the long
side, so the mean the clip would steal stays put instead of
sagging towards mid-grey. At mid-grey the cut is the identity,
so §856's tuned energy is untouched where the eye judges it. The
shader twin makes the same cut on the readback, so the viewport
and the export agree to the level, as the grain parity tests
hold them.

Three kept pictures move by at most four levels — the grain,
grain-tabular and mask-grain renders — and are blessed unpinned
again, as in §856: the gate's process stays 8, and the same
reasoning holds (grain is a finish-only process step; the fork
is unreleased).

Remaining of the rebuild: Roughness' final meaning among the
controls, and the core shared with Spektrafilm. The tone curve
and the Amount's absolute scale still want a step-wedge scan or
bracketed grey-card scans to be measured rather than chosen.
