# §860. The finish gives way between its bands

After §852.

§852 let an export's walk give way between stages to a develop or
open queued behind it, and requeue the frame whole. The finish
behind the walk was still one quantum — seconds at 45–102 MP —
so a slider moved the moment an export reached its finish waited
out the whole pass. Now the finish polls between its bands: at
entry, at the top of each banded loop (the halation pass, the
one-pass finish, and the output sharpen's 256-row bands), and
once before the device finisher is asked (§858). The poll is a
`GaveWay`: the set's cancel, which counts the frame canceled as
before, or a develop or open waiting, which defers the frame —
nothing written, the frame back at the front of the queue whole,
§852's machinery unchanged. The worst wait is now one band, tens
of milliseconds at 45 MP, instead of the whole finish.

The encode is untouched: it runs on the writer threads and does
not block the worker beyond the hand that waits for a turn
(§853). What a cancel or a waiting develop can no longer be
stuck behind is the finish itself. `render` and
`FrameDevelop::finish` now fail with `anyhow` where they failed
with the geometry's `TooLarge` alone — a give-way is not a size —
and the too-large refusal is still downcastable from it, as the
tests now do.
