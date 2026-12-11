# §869. WebGPU races the CPU at load

After §868. A slow adapter — an integrated GPU whose warm run is
seconds where the CPU's is one (a tester's LaMa at 5.0 s on WebGPU
against 1.0–1.5 s on eight CPU cores, 2026-12-07) — was kept for
succeeding at all: the provider list tried WebGPU first and the CPU
only after failures. The CPU now races WebGPU at load, as Core ML
already raced the next GPU provider, and the record settles it.

The race machinery generalizes rather than duplicates: the pair is
Core ML against the next GPU provider where Core ML is in the list,
else WebGPU against the CPU; a tie goes to the pair's first side, as
it did in the race; the winner alone is opened next load, the loser
after it only if the winner fails. The CPU took a constant adapter
name (`cpu`) for its side of the record — it never goes stale, and
without a name no outcome of its could be remembered at all.

Bounded three ways. The race runs only where the record can settle
it: a remembered load. Where Core ML is in the list its race stands
and the CPU after it is still not tried. And only at a free shape,
whose warm run is representative: a load fixed at a shape warms at a
small probe (the denoiser without Core ML), which no race may time
by. The CPU is warmed for its race though a CPU last in line — and a
settled CPU winner, opened first — is not. The remove's UNet, loaded
on one provider with nothing remembered, is untouched, as is the
denoiser's fixed-shape load; a tile-time floor for those is the
roadmap's remainder of this item.

Three alternatives were weighed for the SAM 3 encoder's 46 s WebGPU
session build (§611). Keeping its session across give-backs was
rejected: ONNX Runtime's WebGPU context cache frees nothing while
any session lives, so one kept session would negate every give-back
that dropped it; the card is already kept whole while it has room,
and the compile is repaid only where the card is genuinely short.
A persistent shader cache has no switch in the provider as wrapped.
And timing the build into the race was rejected: the warm run is
what a session then pays per call, tiles included, which is the
Core ML race's standing metric. What SAM 3 gains is the exit itself:
its encoder and decoder load remembered, Core-ML-free and at a free
shape, so on an adapter whose run is slower than the CPU's they
settle on the CPU and the compile is never paid there.

Tests hold the shape of it: a settled WebGPU–CPU race picks the
faster recorded run, a tie to WebGPU, and nothing where a side is
absent, failed or untimed; the winner goes first in either pair.
`Provider::available` is unchanged — what is offered did not change,
only what a load settles on.
