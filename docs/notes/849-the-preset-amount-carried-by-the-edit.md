# §849. The preset amount is carried by the edit

After §847.

Three loose ends from the fork's preset work, closed together.

The keys sheet said less than the handler did. Ctrl+P (the preset
palette), Ctrl+0 (fit) and `|` (split view) were bound in the window
handler but absent from the keys table, so they were unreachable on
the sheet and the consistency tests against it failed. They are
listed now. Shift+P belongs to Match Previous in the Loupe, as an
action of its own; the handler takes it only there and lets it fall
through in the grid and in Cull, where it remains Pick.

Split view's before side was a reset subset of the edit — light,
mixer, colour, B&W, tint, curves, vignette, grain and output
sharpen reset, but grading, detail, sharpen, lens and camera
profile kept — so "before" meant something different there than the
Original the Backslash key shows. Before is the Original now: the
same develop the key swaps in, at the same zoom, centre and
geometry, with the reset subset kept only as the fallback when a
frame has no original to show. The develop panel's head gains a
**Before** button that does what Backslash does and stays lit while
the Original stands, so the key is no longer the only way there.

A preset's amount — how much of it stands, 0 to 200% — was session
state: it lived only while the slider was on screen, and its blend
was a hand-kept list of fields. It is a field of the edit now,
`preset_amount`, written at schema feature level 19 and left out
of a sidecar at the full amount. The blend is driven by what the
preset carries: `blend_carried` mirrors the section and part copy
maps, so a carried section's continuous fields blend between the
edit the preset landed on and the preset's own values (past them
above 100%), a part blends its own field, and switches and choices
— display curve, grain kind, a look's file, masks — take the
preset's at any amount above zero. Two clamps the fork had wrong
are corrected to the fields' own ranges: B&W strength blends to
its maximum of 3, grain amount to 2. Match Previous carries the
amount with the rest of the edit; a sync or a paste keeps the
target's own.

The limits, stated plainly. Re-blending to another amount needs
the edit the preset landed on, which only the session that laid it
holds: reopen the frame and the amount stands in its sidecar and
history, but moving it again means laying the preset afresh (which
lands at 100%). A mask's own look and settings are discrete, not
blended, and a white balance changed in kind — As-shot to Custom,
say — takes the preset's whole.

Two debts from 0.20.0 are paid on the way: the halation section
and a look's preserved luminance were written with no feature
level, and are levels 20 and 21 now, with their census rows; and
the floors tests' simulated newer build derives from the known
level instead of a hardcoded 19 that stopped being newer. One
failure is not ours and is left standing: in a headless run the
cull lightbox test divides by a zero window size in the preview
fetch, a path this change does not touch.
