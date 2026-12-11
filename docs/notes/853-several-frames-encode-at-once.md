# §853. Several frames encode at once

After §852, which left this undone.

The writer was one deep: a frame encoded on its thread while the
next developed, and the worker waited for the file whole before
beginning the frame after (§762). It is now a small pool —
as many threads as cores less one, clamped between one and
four — and a thread that says finished frames strictly in the
order they were handed over, holding back any that finished
early in a buffer keyed by sequence. What is said to a set, and
when (§762's ordering), is unchanged; only how many encodes are
in hand at once moves.

In hand is now a ledger, not a thread: every frame with the
writers carries its sequence, its set, and the bytes §762's
reckoning says it holds, and the worker's room gate asks about
the whole ledger plus the frame in hand against the reserve —
the next frame's develop must still fit beside them, so on a
small machine or with a 16-bit TIFF's worth held the pool
collapses to one deep by itself, as it should. A frame with no
room is written where it stands; a failed send to the pool is
said here and the pool forgotten; a panicking write fails its
own frame alone. Bytes on disk are untouched by all of this:
frames still encode one call each by the same encoders, only
concurrently with one another. The gain is the encode share of
a backed-up batch — on a many-core machine, most of a third of
the wall (§761) — and the cost is the memory the ledger admits,
which is the gate's whole job.

Measured after landing, because the first batch seemed to
charge the pool for contention it did not cause: a 36-frame
heavy batch on the CPU path ran 105–106s at writer depths 1, 2
and 4 alike — the finish and develop sums identical to 0.14's —
so four writers beside a sixteen-thread finish cost nothing
measurable here, and the slower batch that prompted the sweep
was the machine's state during it, not the pool. The depth
remains overridable (`LUMEN_ENCODE_DEPTH`) for machines where
it might differ.
