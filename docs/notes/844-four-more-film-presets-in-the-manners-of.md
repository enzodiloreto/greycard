# §844. Four more film presets, in the manners of

After §127 and §78.

§127 shipped three film presets and no LUT files: parametric
controls under honest names, every number still a slider. Four
more join them, asked for by the names of four popular film
simulations — Fujifilm's Classic Chrome, Classic Neg., Reala Ace
and Nostalgic Neg. Still no LUT files, and still not the makers'
trademarks (§78): each is greycard's own reading of that manner in
the sliders it already has, under a descriptive name of its own.
The naming is nominative in the guide and here, and nowhere in the
preset list itself.

| Asking for | Shipped as | The manner, as built |
|---|---|---|
| Classic Chrome | Faded Chrome | Muted and calm: soft contrast, saturation down overall with the blues and greens down furthest, cool shadows, no grain |
| Classic Neg. | Hard Negative | Harder: more contrast, deeper shadows, faded but punchy color, visible grain |
| Reala Ace | Natural Negative | Natural and high-latitude: a soft highlight shoulder, open shadows, reds and greens kept vivid, fine grain |
| Nostalgic Neg. | Amber Negative | Warm and faded: the warmth in the grading wheels and the warm mixer bands, cool colors down, grain |

## Measured, as §127 asks

The render test in `greycard-render` (`shipped_presets`) renders
the synthetic 64-level frame through each and asserts what the
names claim, in the same currencies §127 settled: mean saturation
against the unpreset frame, and black fraction against the house
rule that a shipped preset crushes nothing. Measured at first
writing, against plain saturation 0.4005:

| Preset | Mean saturation | Pure black |
|---|---|---|
| Faded Chrome | 0.3276 | 0.0% |
| Hard Negative | 0.3766 | 0.0% |
| Natural Negative | 0.4494 | 0.0% |
| Amber Negative | 0.3646 | 0.0% |

Faded Chrome is well down (asserted under 0.9 × plain); Natural
Negative is the one preset of the seven that leaves a picture
*more* saturated, as the natural vivid negative should; Amber
Negative sits below Warm Negative, whose warmth it carries in the
wheels (hue 40–50, saturation 0.03–0.06) and a point-curve lift of
0.05 rather than Warm Negative's 0.07 and wheels at 0.08–0.12.
§127's two traps were both watched: no preset touches `blacks`
below zero, and no wheel is anywhere near the 0.18 that once put
chroma into every neutral.

## Seeding

Nothing new to learn: the four are entries in `SHIPPED` beside the
three, so a store that predates them gains them on the next seed
(their stems are not on the seeded record and no file of theirs
exists), a binned one stays binned, and Restore shipped presets
brings back any of the seven. All four are color looks, so all
four carry Black and white listed and off (§584), bringing color
back over Red-Filter Mono.
