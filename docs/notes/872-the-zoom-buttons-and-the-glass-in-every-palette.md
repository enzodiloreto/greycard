# §872. The zoom buttons step by the keys' factors, and the glass follows the palette

After §871. Two faults found auditing the 0.26.0 glass redesign
(`cc11af26`): the top bar's zoom buttons did not zoom as asked, and
the glass was one dark set of tokens whatever the palette.

The zoom callbacks take a factor, as the keys, the wheel and a
pinch send (1.25 to step in, 0.8 to step out; the whole-frame
steps recognize exactly those). The new bar's buttons sent −1.0
and 1.0, read as factors: in was no change at all, and out
multiplied the level by −1, which the clamp took to 0.02 — the
picture jumped to two percent. The buttons now send the keys'
own factors about the view's centre, and a test clicks the real
buttons by their spoken names and holds both steps.

The glass tokens stood on the Theme global alone — one dark
gradient, fallback, border, highlight and shadow for every
palette — while the ink over them flips with the palette. On
Light, dark ink sat on dark glass across the bar, the stacks,
the panel and the dock, near unreadable. The tokens now live in
the palettes' `Tones`, beside the surfaces they cover: Charcoal
keeps the redesign's values exactly, Lambda takes Charcoal's,
Grey a mid version of its own, and Light a pale glass with dark
borders and shadow. The slider track, likewise one white veil
for every palette, is a palette tone too. Everything else the
audit asked after was as designed: four glass panels, none
nested; the canvas gradient the one literal color in the shell.
