# §868. Point colors in a mask follow the mask

After §867. The last remainder of §857: picked point colors (§857)
now live in a mask's look as well as on the whole frame, and follow
the mask's weight instead of covering the frame.

The schema is `Look.point_color`, a `Vec<PointColor>` beside the
local grain, omitted when empty; feature level 23 holds an edit
whose adjustments carry any. The global points keep their level 22
and their own field, and `Edit::look`'s projection carries the
global list into the look it builds, as the grain's does.

In the finish, the global points still go on first, whole. Then
each local's points go on in turn, blended by that local's weight:
the point pass is computed for the pixel and mixed toward it by
the weight, so a soft mask edges the shift in and out as it does
every other local adjustment. On the GPU the locals' storage
struct gained the same three per-point vectors the global carries,
the one point function takes its arrays and a reach slot (the
global passes the selected point for the §862 reach overlay, a
local passes none), and the locals loop already in the shader
hands over its per-pixel weights, so no mask is evaluated twice.
The reach overlay stays a global-points view in this slice.

The develop panel's point color section now opens for a selected
mask as it does for the mixer, the dropper picks into the mask's
list, and the section's header reset puts a mask's points back
(the global's was wired with the section itself). Reading the
panel writes the selected list, global or the target mask's,
whichever is being edited.

Two tests hold it: at weight zero a local's points change nothing,
at one they shift the picked color whole, and halfway lies
between; and the shader's answer sits within the usual bracket of
the CPU's over a full-weight mask. The variant validation caught
one real bug on the way: the reach weight was declared inside the
OKLAB feature but read outside it, which the explorer variants
without OKLAB rejected; it now lives at function scope.
