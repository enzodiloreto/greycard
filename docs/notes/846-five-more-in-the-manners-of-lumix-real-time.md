# §846. Five more, in the manners of Lumix Real Time LUTs

After §845.

Five more asked for by name: Panasonic's Lumix Real Time LUTs
Dramatic BlockBuster-S, Smoky Color-S, Bloom, Backlight-N and
Nisebeni. Still no LUT files, and still not the makers'
trademarks (§78, §844, §845): parametric readings in the sliders
greycard already has, under honest names, the naming nominative
in the guide and here and nowhere in the preset list itself.
These are looks built on contrast, wheels and mixer bands rather
than on film stocks, but the parametric controls carry them the
same way they carried §844's negatives.

| Asking for | Shipped as | The manner, as built |
|---|---|---|
| Dramatic BlockBuster-S | Cinema Teal | Cinematic teal and orange: teal shadows and warm orange highlights in the wheels, warm bands up, yellows and greens down, film-like contrast, grain |
| Smoky Color-S | Smoky Matte | Smoky and matte: muted highlights, a lifted black, the warm colors taken out of saturation, the blue kept, fine grain |
| Bloom | Clear Bloom | Clear and ethereal over a wide dynamic range: open shadows, soft highlights, blue in the shadows, blues and greens kept deep |
| Backlight-N | Warm Backlight | Soft and warm for backlit scenes: shallow contrast, lifted shadows, warmth in every wheel, skin lifted by vibrance |
| Nisebeni | Crimson Shadows | Red in the shadows: a crimson shadow wheel against harder contrast, greens kept crisp for landscapes, grain |

## Measured, as §127 asks

The render test in `greycard-render` (`shipped_presets`) asserts
what the names claim, against plain saturation 0.4005 and Vivid
Chrome's 0.5255 (§845):

| Preset | Mean saturation | Pure black |
|---|---|---|
| Cinema Teal | 0.5026 | 0.0% |
| Smoky Matte | 0.2948 | 0.0% |
| Clear Bloom | 0.4638 | 0.0% |
| Warm Backlight | 0.3879 | 0.0% |
| Crimson Shadows | 0.5003 | 0.0% |

Cinema Teal is punched up past plain but held short of Vivid
Chrome: at first writing its wheels (teal 0.07, orange 0.05) put
it past Vivid at 0.542, and the manner is an accessible grade,
not an ultra-vivid one, so the wheels came down to 0.05 and 0.04
and the mixer with them. Smoky Matte is now the most muted
preset shipped, below Faded Chrome's 0.3276. Clear Bloom holds
the picture's color with its softness in the tone. §127's two
traps watched: no `blacks` below zero, and no wheel above 0.06
— Cinema Teal's teal shadow wheel, the strongest here, is 0.05,
at the 0.06 §844 held to.

## Seeding

As §844 and §845: entries in `SHIPPED` beside the nine, so a
store that predates them gains them on the next seed, a binned
one stays binned, and Restore shipped presets brings back any
of the fourteen. All five are color looks, so all five carry
Black and white listed and off (§584). §845's count of nine is
superseded by this note.
