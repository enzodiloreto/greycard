# §864. The lens corrections chain on the device

After §850.

A lens step in a walk is a list of corrections, and the device ran
each one that moves as its own whole trip: upload the picture,
correct it, download it, then the next correction uploading the
result again — a full-float frame up and down the bus per moving
correction, where a profile's distortion, its CA and its vignetting
are three. The walk's lens now runs resident when any correction in
the chain moves (§850's deferred fusion, the one of its three that
the existing formats allow): one upload, [`Context::correct_lens_image`]
per correction chained picture to picture on the device, one
download back to the working picture the walk commits. A chain of
corrections that move nothing stays the CPU's multiply, quicker than
the trip for it; in a chain that does move, the multiply is the
shader's own moves==0 branch.

The kernel grew a second entry. `correct` writes its band to an
RGBA32Float texture and reads it back; `correct_planes`, over the
same computation factored into one `corrected()` both entries call,
writes the planes of a picture texture instead — the format the next
correction reads, so the chain never leaves it. Its layout is
`layout_at`'s for the subset it uses: the uniform and the source at
0 and 1 as before, the planes at 3 where the banded entry's texture
sits at 2. The corrected picture carries `TEXTURE_BINDING` beside
its storage binding, being the next correction's source; the chain
test caught its absence on the second correction.

The parity is exact, not bracketed: `correct_lens_image` into a
download is `correct_lens` bit for bit — same kernel, same bands,
f32 planes against f32 texels — and two corrections chained on the
device are the two in sequence through the upload and download,
bit for bit (`corrections_chain_on_the_device_bit_for_bit`). The
walk's places are unchanged (the step was Gpu and is), and an error
mid-chain still falls the whole step back to the CPU with the
working picture untouched.

Left deferred from §850: demosaic into the profiled denoise (the
demosaic's bands write an interleaved buffer; feeding the denoise
from a picture texture wants a deinterleave, and the pair's own
threshold search reads its detail back regardless) and CA into the
demosaic (shared band buffers across two kernels' bandings). Both
want their own kernel work and parity proofs; the lens was the
chain the formats already allowed.
