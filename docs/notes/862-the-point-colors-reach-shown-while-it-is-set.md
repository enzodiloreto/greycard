# §862. The point color's reach, shown while it is set

After §857.

The §857 remainder had two halves: the reach shown as a mask while
a point is set, and points inside a mask. The first lands here, in
the viewport only; exports and the CPU finish are untouched.

`View` gains `point_mask: Option<usize>` beside `point_color`,
packed as `points.y` (the selected index plus one; zero is off,
the familiar `points.x`-is-the-count neighbour). The shader's
`point_color()` already computes every point's weight to apply
its shift, so it now returns the shown point's weight in its `w`
and `fs_main` stashes it as `point_w`; where the locals' mask
overlay runs at the end of the shader, the same red —
`mix(d, (1.0, 0.15, 0.15), 0.6 * w)` — is laid by `point_w`. No
second pass, no new texture: the reach the shift uses is the
reach that is painted.

When it shows is the panel's call (`point_mask_of` in
`panel/color.rs`): the Point Color section's new **Show reach**
toggle, or automatically while the PointColor dropper is in hand,
so a pick is answered by its own reach at once. The export
finisher's `View` comes from `View::with_look`, which leaves
`point_mask` at `None`: a showing never reaches a file.

# The pick now reads at the finish's exposure

Landing the mask exposed a quiet §857 slip. The dropper centered
a point from `finish::sample(px, None, light.exposure)`, but the
finish measures a pixel's lab after the full gain —
`kind.lifted(edit).baseline(light) + light.exposure` (before any
vignette stops) — at `finish_pixel_display`. The picked center
was therefore off by the baseline's cube-root scaling (about
×1.2 in lightness and chroma for a default frame): the reach
still sat on the clicked color, but not where the finish would
weight it most. The arm now samples at the finish's exposure,
and routes through `develop-changed` so a pick saves and the
worker's finish sees the point without waiting for the next
slider. The parity test that caught this
(`a_shown_point_colors_reach_paints_where_it_acts`) paints the
home pixel to the exact overlay mix within 3/255 and leaves a
far-hue pixel untouched within 1.

Still open from §857: points inside a mask, following the mask's
amount.
