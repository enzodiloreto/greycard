# §847. A preset picker above LOOK

After §846.

A **PRESETS** section now stands in the Develop panel, above
**LOOK**, holding one dropdown button: pick a preset there and it
lays over the edit as a click on a name in the left pane does —
the same callback, one history step, on every selected frame.

The left pane's **PRESETS** stays, and stays the place to manage:
favorites, groups, removing, importing and saving have no menu
equivalent a menu could carry readably, and past what the window
holds a menu stops (`MenuFit`, as every list-fed menu does) where
the scrolling list does not. The picker is for a hand already on
the develop panel, not a replacement.

## The menu

`panel::preset_list::show` fills a second row model,
`preset-menu-rows`, from the same `rows()` with no folds passed,
so every preset is in the menu whether its group is folded in the
list or not. A group or Favorites header is a greyed entry in it,
as the mask parts' group names are; Favorites repeats its presets
under it, as the list shows them. The button is dead with no frame
selected or an empty store, and with an empty store the section
says so in place.

The section takes its place in the develop order between **MASK**
and **LOOK** — visible on Develop alone, so it takes no room on
the Masks tab — and saved orders gain it there by `reconcile()`,
after the nearest named neighbour above, as any new section
would. Its fold is its own (`preset-picker`): folding the left
pane's PRESETS leaves the picker open, and the other way round.

No edit-schema, render or CLI change: a pick is the left list's
pick, and everything the picker reaches was already reachable.
