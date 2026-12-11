# §870. A frame pinned beside the edit

After §869. The roadmap's reference view, at the size asked for:
Shift+R (or the Reference button beside Split) pins the current
frame, and its kept preview is drawn into the left half of the
window beside the edit. The panel stays live and the reference is
untouchable — it is a second picture drawn over the first, nothing
more — and the pin is kept across frame changes for the run, and
no longer: nothing is written to disk. Pressing the key again (or
the button) clears it. The Before/After split view takes the
window over the pin while it is on.

The pinned frame is drawn from the developed preview the
thumbnails keep, so it costs no second develop: the same preview
the cull loupe shows, fitted into the half by the tiles' own view
logic, turned as its frame is. Where that preview is not made yet
the half simply waits for it. The preview's texture is made once
and kept beside the renderer, keyed by the cell and the preview's
id, so a redeveloped frame brings a new texture and a stale pin of
the same cell refreshes itself.

In the renderer, `render_with_tile` draws the edit as `render`
does and then draws the encoded tile over its rectangle in the
same target. The composite caches under both views, the tile and
its rect, so a window at rest costs nothing; and a plain `render`
afterwards draws again rather than showing the composite from
cache — the tile is not the edit. The drag's half-size drawing,
which the split view already had to reckon with, scales the
tile's view with the rest.

What waits, as the roadmap had it: the reference redeveloped at
the viewport's size and following a proof, zoomed with the edit.
Matching color and exposure across frames (issue 339) is what the
pinned preview is for; the full version waits for someone to ask.
