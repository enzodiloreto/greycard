# §852. An export gives way to a develop

After §851.

An export frame was an indivisible quantum: between frames a
develop always went first, but a frame once begun ran its whole
walk and finish — seconds, longer with a learned denoiser —
while a slider's develop waited in its slot. The queue now
carries a waiting flag: `Worker::send` sets it for an open or a
develop (an aside included), and the pick loop clears it when
the queued job is taken. An export's walk polls it where it
already polls its set's cancel — between stages and inside the
stages that can stop part way — and gives way the same way,
under a different word: canceled frames are passed over, a
deferred frame goes back to the front of the export queue whole
and is begun again after the develop, nothing said of it to the
set and nothing written. The walk's own checks catch a send
arriving in its last stages, before the finish; the finish
itself is still not polled, so a develop sent while a frame is
finishing waits out that finish — the smaller half of the wait,
and the half the banded finish will want a poll per band for.

Two larger pieces of the same tranche stay undone. Parallel
encode: the writer is still one deep, one frame encoding while
the next develops, and widening it to a bounded few in flight
needs an inflight memory ledger and an in-order settle buffer,
with the room gate of §762 deciding the depth per frame — the
gain is bounded by the encode share when the queue is backed
up, and the ordering proofs are the work. GPU finish: the
shader finish still cannot be the export finish — it renders an
8-bit target where a 16-bit TIFF needs 16, its halation runs on
the encoded picture at half size against the CPU's display-
linear whole, it neither dithers nor makes grey, and its
geometry is sampled where the export's is exact (§221) — so an
export finish on the card is a per-format decision with its own
parity harness at export size, not a reuse. Both are recorded
here rather than landed half-proved: the preemption above is
the piece that changes what the hand feels.
