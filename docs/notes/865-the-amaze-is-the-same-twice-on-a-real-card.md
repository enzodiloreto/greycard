# §865. The AMaZE is the same twice on a real card

After §864. The roadmap carried the report for a while: on an RTX
5070 Ti two runs of one build matched on 1035 of 1698 outputs, the
differences at x mod 128 in 32 to 63, within tolerance; bit-exact on
the software device. It was two bugs, both invisible on lavapipe,
which runs everything in order — and both reproduced on this
machine's RADV card, where the amaze tests had been failing (the
batch-seam bit-exact assert and the noise reference) since before
this session.

The first bug is dispatch ordering. `submit` dispatched all sixteen
AMaZE kernels inside one compute pass, and WebGPU does not order
dispatches within a pass: the passes read the planes the one before
wrote, so on a driver that overlaps them the values are whatever
races. The demosaic's `run` (rcd, then the dual's mask, then vng4)
and the X-Trans pipeline (bounds, fill, green, the refinements, the
derivative, homogeneity, output) had the same shape. Each kernel
now runs in its own pass. The values moved — the noise reference
went from 0.124 to 0.095 against its bound — but the tests still
failed, and a probe (whole against whole, whole against batches)
showed why: still nondeterministic, even in one 128×128 tile, with
the differences clustering at the tile-local columns of the
wavefront boundaries, 64 and 128.

The second bug is visibility inside passes 6 and 9
(`green_at_chroma`, `diagonal_weight`). A thread per column walks
the rows in order; at row r it reads the four diagonal neighbors
in HVWT (pass 6) or PMWT (pass 9) — the ones in row r−1 already
rewritten by the neighboring threads, the ones in row r+1 not yet —
separated by a `storageBarrier()` a row. That is race-free in the
memory model, but on RADV the barrier did not retire stale cache
lines across waves: a thread could read the pre-rewrite value of a
diagonal neighbor, and whether it did depended on scheduling, by
about an ULP at a threshold. The two planes are now read and
written through an atomic view (atomic `u32`s holding bitcast
floats — `atomic<f32>` would need `SHADER_FLOAT32_ATOMIC`, which
the contexts do not request). One alias binding serves both
passes, pass 6 binding `s1`'s buffer there and pass 9 `s3`'s,
because the layout already sat at the eight-storage-buffer limit
and a second alias binding would not fit. Atomics bypass the cache
the barrier was failing to flush.

With both fixed the probe agrees with itself everywhere — whole
against whole and against batches of 1 and 3 tile rows, gradient
and noise alike, 0 differing samples at 128², 200² and 300×270 —
and the suites follow: amaze 4/4, demosaic 9/9 (the bands test
included), and the whole lumen-gpu suite green for the first time
on this machine. The engine's three headless exports_alike tests
(window against command line, 16-bit TIFF equality, device lent
both ways) pass now too; they were failing on the same
nondeterminism between the two runs they compare. The probe was
temporary and is deleted; the comments at the three dispatch sites
and the atomic binding carry the reasoning.
