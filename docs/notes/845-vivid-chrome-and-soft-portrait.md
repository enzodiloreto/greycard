# §845. Vivid Chrome and Soft Portrait, in the manners of

After §844.

Two more asked for by the names of Fujifilm simulations: Forte
Chrome, the new X-T6 simulation modeled on Fujichrome Fortia SP —
ultra-high saturation and hard contrast past Velvia, for
landscapes, blossoms, sunsets, greenery and skies — and Astia, the
soft portrait transparency: flattened highlights, smooth and
faithful skin, saturation held rather than pushed. Still no LUT
files, still not the makers' trademarks (§78, §844): parametric
readings under honest names, the newest pair at the two ends of
the transparency table §844's Faded Chrome sits in the middle of.

| Asking for | Shipped as | The manner, as built |
|---|---|---|
| Forte Chrome | Vivid Chrome | Ultra-vivid: the hardest contrast here, saturation up everywhere with reds and blues furthest, hard highlights and shadows, no grain |
| Astia | Soft Portrait | Soft portrait: highlights flattened, the shadow end kept a little hard, skin's mixer bands down a touch, blues and greens kept, super-fine grain |

## Measured, as §127 asks

The render test in `greycard-render` (`shipped_presets`) asserts
what the names claim, against plain saturation 0.4005 as measured
in §844:

| Preset | Mean saturation | Pure black |
|---|---|---|
| Vivid Chrome | 0.5255 | 0.0% |
| Soft Portrait | 0.4411 | 0.0% |

Vivid Chrome is the most saturated preset shipped, past Natural
Negative's 0.4494 — the manner is past Velvia, let alone past the
negatives. Soft Portrait sits just under Natural Negative and
above the unpreset frame: balanced, holding the picture's color
while the highlights go soft, neither muted like Faded Chrome nor
pushed like Natural Negative. §127's two traps watched again: no
preset touches `blacks` below zero, and no wheel exceeds 0.02.

## Seeding

As §844: entries in `SHIPPED` beside the seven, so a store that
predates them gains them on the next seed, a binned one stays
binned, and Restore shipped presets brings back any of the nine.
Both are color looks, so both carry Black and white listed and
off (§584). §844's count of seven is superseded by this note.
