# §873. Repairing the tests the glass redesign broke

The glass redesign (0.26.0) landed with the lumen-ui bin suite at
309 failures. Most were tests reading the old layout; a few were real
bugs the new layout exposed. This repair brings the bin suite to
2394 passed / 8 failed (9 ignored), against a 0.25 baseline of 23
failures: all 8 remaining failures are verified pre-existing on the
0.25 tree unchanged (two keys tests, deliver cancel, assets bin
sweep, original backslash, two schema-version-19 sidecar tests, and
rows unreadable batch rating). The lib suite is clean (390 passed),
including one latent engine panic fixed on the way.

Production bugs found and fixed in the glass code:

- Opening the grid stranded keyboard focus on the destroyed panel
  button (or the search field): G and Alt+arrows were dead after
  the grid opened. The changed grid-open handler now returns focus
  to the keys scope (`app.slint`).
- The proof pill sat at the window's top-left, under the floating
  glass top bar, unclickable by mouse. It now sits below the bar
  and right of the left pane (a new `chrome-left` binding).
- The strip arrow's clears() sampled the crop's edges and middle
  and added the old left-pane offset, both wrong for the
  full-window viewport: it now tests span overlap against the
  crop's whole span.
- `shrunk(picture, 0)` panicked on `clamp(1, 0)`; a size of 0 now
  leaves the picture as it is.
- Choice sheets (the collection picker) could open without their
  search field holding the keys, so typed text and arrows were
  lost; the field is focused on a zero timer after open.
- Two fields had no accessible name (the panel search and the
  presets filter), and four texts duplicated their controls' names
  to a screen reader; labels added, roles none'd.
- Double-clicking a section header's reset icon folded the section
  on the second click once the icon disappeared; `reset-slot` now
  keeps its touch area swallowing clicks for a 400 ms cooldown
  (`section.slint`).
- At 1366 px with the left pane at its widest (455 px), the grid
  header's added Open folder / Import buttons and Rejects button
  could be squeezed by a few pixels; header `PanelButton`s now pin
  `min-width: self.preferred-width` and eliding header texts set
  `min-width: 0px` so the selection name yields instead (`grid.slint`).

Test adaptations, each to the glass shape rather than weakened
assertions: the tabbed left stack (`testing::left_tab`), slider
track and label aims (`track_middle`, `slider_label`) since a press
above the track is ignored, full-window viewport coordinates, the
panel-view floor the glass panes actually measure (208 against the
214 the fit accounting reserves), the amber Charcoal accent, the
840px preferred height and 1180x720 least size, the spoken-names
floor counts for the new tab structure, and the fit menu's
Rust-asked opening — which renders for the capture path but does
not grab keyboard focus in the testing backend when shown from a
property change, so its picking is exercised through the
right-click path a user's would be.
