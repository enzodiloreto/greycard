# §855. Toning after a grey look

After §854.

A monochrome look left the user no way to tone the picture at
full Strength (§665): tint, grading and the color curves all
ran before the look table, so at Strength 1 the table — which
outputs grey — erased them. When the table is a grey one, the
global tint, grading shade and color curves now run after it
instead, in the same order they ran before: point curves,
shade, tint. The table itself, and everything ahead of it
(exposure, mixer, colour, the black and white section, the
tone and display curves), is untouched, and a colour look
changes nothing at all. A local adjustment keeps its old
placement — its tint, curves and shade still run before the
table, blended with the globals around it — so the toning that
survives a grey look is the global one, which is the one a
monochrome style is toned with.

The shader twin carries the same split: the grey flag the
look's parameters already held (`look_min.w`) decides, the
locals' curves run where they ran, and the global table,
shade and tint apply after the lookup. Both sides are pinned
by tests — on the CPU the tint's spread survives a grey table
and vanishes under a colour one; on the device the toned
picture matches the CPU's within the usual bracket.
