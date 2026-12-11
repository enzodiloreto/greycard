# §859. The binned develop stands in while the full one runs

After §858.

Opening a frame at the fit view used to wait for the whole
develop — about 7 s at 102 MP, 1 s at 24 MP on an M5 — with
the camera's JPEG standing in for the switch (§134). Now the
worker delivers a proxy first: the reduced develop §270 built
for the edited thumbnails, run on the already-decoded raw
with the frame's own edit, binned 2x2 (3x3 for X-Trans) before
the demosaic. It lands as a develop marked a proxy, and the
panel shows it under the full geometry at the fit zoom, at
binned size, while the full develop of the same generation
runs behind it and replaces it when it lands. At rest the fit
view is still the export; the proxy is a placeholder and not
a mode (§90, §115), and it never rests: it does not become
the frame's picture, no save is taken from it, it does not
clear the developing state, and zooming past 1:1 drops it
rather than magnify a quarter-size picture. Its arrival also
takes the camera JPEG's placeholder down, so the switch the
user waits through is the binned develop of their own edit,
not the camera's rendering of a different one.

The proxy is refused where it would lie: a picture that does
not bin (small frames demosaic at full size anyway), an edit
whose fills the reduced walk refuses, and anything that is
not a raw. Learned denoise is absent from it — the models
see the full picture — so a denoised frame's placeholder is
noisier than its landing, which is the honest direction.
The cost is a second walk's prepare and CA, redone by the
full develop behind it; the binned walk itself is a quarter
of the pixels, on the CPU, and the first picture the user
judges is far sooner than the camera JPEG's stand-in was
ready. Drags keep §851's throttled full develops; the proxy
is only for the wait.
