# §850. Staging buffers pooled on the Context

After §849.

The banded GPU passes each created their read-back staging buffers
per call — two 16 MB buffers for a transfer, two more for a lens
correction, two more for a demosaic. A frame of 45 MP or more pays
that creation several times over, and the allocator's churn with it.
The buffers now come from a pool on the Context and go back when
the pass is done with them, unmapped and with no map outstanding,
held to 256 MB so the pool itself stays the small price it is.

Three places pool: `read_region`, the lens correction's read back
and the demosaic bands' read back. Each already waited for its
maps and unmapped every band before returning, so the contract —
a buffer enters the pool only unmapped, nothing pending — costs
nothing there. The upload side does not pool: its staging is
created mapped, filled in place, and may still have a copy in
flight when the call returns, which is exactly the state a pooled
buffer must never be in. Its two 16 MB buffers are created per
call as before.

The bigger fusions this was meant to make room for stay undone,
and the reason is the same at each: the passes write interleaved
buffers or a single vec4 texture, never the three R32Float planes
a resident picture is made of. Demosaic's kept detail is an
interleaved accumulator; the lens kernel writes one rgba target.
Writing planes means new shader entries and bind groups per pass,
each with its own parity proof against the CPU reference, which
is a pass each, not a switch. Until one of those lands, the walk
still round-trips between the in-memory stages, and the pool
makes each round trip cheaper rather than rarer.

Two AMAZE GPU tests and one banded-demosaic test fail on this
machine at HEAD and with this change alike (a driver divergence
in the dual pass's later bands); the pool changes no result, and
the lib tests that can run here pass.
