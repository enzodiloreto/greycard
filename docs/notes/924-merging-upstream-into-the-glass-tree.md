# §924. Merging upstream into the glass tree

Upstream's `master` (120 commits past the shared base) carried the
effects and lens-blur develops (§904, §905, §907), the jobs list, the
film crate, filter presets, the beside view, and the Library filter in
sections and columns (§923). Our tree carried the glass redesign
(0.26.0) and its test repairs (§873). This note records how the two
were joined, where they disagreed, and what had to be repaired in
either to make one tree.

## Conflicts that were both right

- **Edit schema levels.** Upstream took 19 (effects) and 20 (lens
  blur); ours had taken the same numbers for the preset amount and
  the finish halation. The union keeps upstream's two and renumbers
  ours by two: 21 preset amount, 22 the finish halation, 23
  `look.preserve_luminance`, 24 point color, 25
  `adjustments[].look.point_color`. `KNOWN` is 25. The census gained
  the new sections' fields, and `docs/guide/preset-format.md` carries
  them now.
- **Two halations.** Ours is a finish-stage effect
  (`Edit.halation`, level 22); upstream's is a develop-stage effect
  (`Edit.effects.halation`, level 19). They run at different scales
  (the finish's radius is a fraction mapped through
  `0.0025 + r * 0.0225`; the develop's is a distance), so sharing the
  `halation-*` properties corrupted the finish's radius and threshold
  on every edit shown, recording phantom steps. The finish halation
  has its own properties now (`halation-finish-*`); the develop one
  keeps the original names, as its tests read them.
- **Library schema.** Our pair precompute and their camera-words
  reset share step 28; their RAF style reset is 29 and the Ricoh
  reset 30. `SCHEMA_VERSION` is 31.
- **Notes.** Upstream numbered its new notes 844-893 over ours.
  Theirs moved by thirty to 874-923; this note is 924. The index in
  `docs/notes.md` follows.
- **The crop key.** Ours bound Crop to R alone; upstream made it the
  tool key C with R as its alternate, beside the R/W/M+H tool keys.
  The merged table takes upstream's shape (default C, alternate R):
  pressing R still enters the crop, because an unmoved alternate
  resolves to its default. The dead `chord == "R"` arm in the Slint
  handler went with it — an alternate never arrives raw.
- **Metadata's place.** Upstream moved the metadata fields to an
  Info tab and a Library sidebar over the grid; the glass tree has a
  metadata tab in the left pane beside the grid (§873) and a
  Metadata section at the foot of Develop, sharing one fold. Both
  survive: the pane tab and the slot keep HEAD's fold, the Info tab
  and the sidebar keep upstream's computed `library-right` (the pane
  tab is not hidden by it), and the PanelHead steps aside on the Info
  tab as upstream's does. The splice had dropped "metadata" from the
  library and develop orders entirely; it is restored at the foot of
  both, as HEAD had it.

## What the glass kept, and what moved into it

The glass layout wins wholesale: floating panes, the tabbed left
pane, the lightbox. Upstream's windows that had no glass home were
ported into it rather than rebuilt as bars:

- The **jobs button and list**, the **update chip and list**, and
  the **lost-GPU banner** sit in the glass top bar as elements of
  `App` now (`top-jobs-button`, `gpu-again-button`), where upstream's
  TopBar component carried them. The footer Help button already
  carried the Help menu; it gained the `help` key the strip test
  reads.
- The **beside view** (§893) got its pane back: the splice had kept
  the properties and dropped the `BesidePane` instance and the
  view's beside bindings. The pane takes the left half of the glass
  canvas with the same 4px gap as upstream's split.
- The **export sheet** and **scopes** are upstream's files whole
  (the glass scopes' heights kept: 160/60/96), with the head's
  added declarations on top.
- The **library filter** is upstream's sections and columns (§923).
  Our flow-layout header's range rows have no counterpart there —
  an ISO or focal range is now picked from a Metadata column — so
  the eighteen tests that measured the range rows and the wrapping
  header chips were deleted; the column tests that replaced them
  were already in the merge. The dead range helpers in `library.rs`
  went with them.
- The **film crate** keeps its upstream package name and cache path
  (`greycard-film`); its tests' `greycard_core::` paths were swept
  to `lumen_core::` like the `GREYCARD_*` env names in our crates.

## Repairs the merge exposed

- **Slider holds.** Our slider latches `SliderKeys.dragging` on
  press; upstream's hold release (tab change, window release) ended
  `SliderHold` but left the latch set, so the save timer deferred
  forever and a held drag recorded no step. `hold_dropped` and
  `hold_ends` clear the latch now.
- **The preset bin's Escape.** The bin was a bare rectangle with a
  touch area: clicking it left focus in the search field, whose
  editor swallows Escape, so its Cancel was dead to the keyboard.
  The bin has a focus scope now (Space and Return ask; anything else
  passes through, the keys scope not being its ancestor), and proves
  Escape is its Cancel again.
- **Edge arrows.** The splice had grafted upstream's top-bar offsets
  into the arrow maths, shifting every arrow by the strip height
  over the glass canvas. HEAD's formulas are back (the upstream
  quiet-arrows terms kept).
- **Tab over the grid.** Upstream's Tab cycles both sidebars over
  the Library grid; glass's Tab takes the left pane alone. The left
  alone behaviour is restored for the non-lightbox branch.
- **Newer-build fixtures.** Six tests wrote sidecars at schema
  level 21 to stand for a newer build; with the union that level is
  our preset amount, no longer newer. They write 26 now.

## Tests, recounts, and heights

The merged develop stack is taller (effects, lens blur, and the
restored metadata slot), and the panel builds only what is in view,
so a handful of tests that measured the old stack's fit were given
taller windows (the entry slider tests, the order slot counts, the
section-at-the-foot case) — the same calibration those tests carry
by design, noted at each site. Counts that name the union follow
it: the walk's panel choices (20), sync's sections (22), the
spoken-names pins (the Info tab is a new place; the export sheet's
radio groups are 24), the least window (1180, our `min-width`),
and the browser's cells per screen (the upstream header stands
taller, one row fewer). The shares gap tests are upstream's
stacked-pane shape, which the glass pane cannot show — one block
built at a time — so they pin the tabbed truth instead: no hand in
a gap that cannot move.

Result: the bin suite is at 2605 passed with the two failures that
were already failing before the merge and are verified unchanged
(the held Escape in the crop, the deliver cancel set), and the one
keys baseline the crop-key change settled (Radial in cull) passes
now. The lib suites are clean except the viewport's RADV-backed
scopes and peaking tests, which fail identically on the pre-merge
tree.
