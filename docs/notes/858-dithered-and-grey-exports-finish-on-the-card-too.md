# §858. Dithered and grey exports finish on the card too

After §857.

The GPU finish of §854 took plain 8-bit sRGB frames: full
size within the texture limit, identity geometry, no dither,
color. Dithered and grey exports join it, and the trick is
that neither needs the shader to change. The card renders
the encoded RGB picture as before; the dither is then laid
on the readback bytes — the same triangular hash the CPU
dither uses, at the same pixel and channel, on a value
already rounded to a byte, which puts it within a level of
the float dither it replaces — and a grey export is the
luma of those same encoded bytes, the CPU grey arm's own
formula (0.2126/0.7152/0.0722, sRGB to sRGB), dithered or
rounded exactly as the arm asks. The parity test holds both
to the CPU within the finish's usual three levels, dithered
JPEGs included; the §762 byte-for-byte guarantee still
covers only frames the CPU finished.

Still on the CPU, and now the whole of the GPU finish's
roadmap remainder: tiles past the texture limit, 16-bit
exports (the viewport's target is 8 bits), and halation,
whose CPU order — after the look, and instead of the output
sharpen — the shader does not reproduce.
