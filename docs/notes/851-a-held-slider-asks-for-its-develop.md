# §851. A held slider asks for its develop

After §850.

A base slider drag used to ask the worker for nothing until the
hand rested and the 300 ms debounce ran out: the viewport previewed
what the shader could over the stale develop, and Detail, dehaze
and the capture sharpen — everything baked into the worker's
picture — stood still for the whole hold, then landed at once.
At 102 MP the landing after the rest was itself seconds (§479).
Now a held drag asks at a throttle instead: while a slider is
held and the view is at fit or wider, the panel sends a develop
every 150 ms with the edit as it stands, through the same job,
generation and slot as the rested one. The worker resumes it from
the kept Patched picture as any later develop does, the Seen
first round shapes its sharpen to what is on screen, and a newer
send supersedes a running round between stages, so the hand
never queues stale work behind itself. When the hand rests, the
debounce sends nothing if the last mid-drag develop has landed
with the edit standing; if the edit moved since, it sends as
before, and the picture at rest is still the rested develop's,
settled whole.

No proxy picture is made, and no new job kind: a develop begun
mid-drag is the full develop, thrown away only in the sense that
the next one replaces it. That is the deliberate cheapness of
this slice — the stages it makes visible are the ones a resume
already reruns, so what it costs is one resume per 150 ms of
holding, against a standing picture that no longer lies about
Detail until the rest. Past 1:1 it does not send: there the
picture is judged at its pixels, and a mid-drag develop's Seen
sharpen would be discarded by the settle anyway. Half-res drag
drawing is unchanged beside it; the two compose, the develops
landing at full size under a half-size target.

Left undone, as §479 left them: a develop at viewport scale
(the Seen round is the sharpen-only half of that, and it now
runs mid-drag too), and the true proxy of §90 — a binned or
halved picture developed while held, judged at fit and replaced
whole at the rest. The throttle here is the seam either would
plug into: the panel already knows how to ask mid-drag, and the
worker already knows how to supersede.
