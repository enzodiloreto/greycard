# §866. The demosaic stays on the card for the denoise

After §864.

A profiled denoise behind a device demosaic used to pay for the
picture twice: the demosaic downloaded its RGB whole (twelve bytes
a pixel through a staging buffer a band at a time), and the
denoiser uploaded the same bytes back in bands, plus a CPU pass
over every sample for the peak the profiled means gate on. The
demosaic now lands in a device picture instead, and the denoiser
reads it there.

The demosaic's kernels write an interleaved band buffer, as they
always have. A new kernel, `split_planes`, deinterleaves each
band's interior into the three planes of a picture texture
(`PICTURE_OUT`, the lens chain's §864 form) as the band finishes,
in the demosaic's own submit — no staging buffer, no map, no
download; the bands' consumer has nothing to receive. The dual
methods split only their final run: the detail search still reads
its detail on the CPU, as it always has. The pure AMaZE and the
Markesteijns have no image form yet — AMaZE's output path is its
own module's — and the CA still hands its corrected samples to
the demosaic through the CPU, as §850 left both.

The denoiser's band fill is a `BandFill`: a CPU slice as before,
or the picture, copied band to band on the device
(`copy_texture_to_texture`, layer by layer). The peak, when the
profiled means need it, is a kernel of the same shape: an
`atomic<u32>` cell taking the bitcast max of the non-negative
samples, staging-buffered out — the §865 atomic view, and the
same started-at-zero max the CPU takes. The denoiser's tail is
unchanged: its answer still reads back a band at a time, so the
fused run saves the demosaic's download and the denoiser's
uploads, not the final read. A fully resident tail — the answer
left in its texture for whatever reads it next — is the §850
remainder now.

In the walk, `run_end` groups a demosaic whose denoise stands
next on the device (RCD, VNG4, and the two duals) into one run,
and the demosaic's arm runs the pair: demosaic into the picture,
`denoise_profiled_image` on it, the bytes down. The fallbacks are
the unfused ones, kept where they were. A monochrome frame
declines whole, as its denoise alone does. A frame with no noise
model takes the plain demosaic and the denoise's empty GPU place
beside it. A denoise the card fails or has no room for leaves the
demosaic standing: its picture comes down and the CPU denoise
takes it from there, places `[Gpu, Cpu]` as when the two ran
apart — the failure-injection tests hold exactly this. A give-way
still propagates and stops the run.

Parity is bitwise, not bracketed: the image demosaics download
to the downloaded demosaics' bytes, and the image denoise returns
the buffer denoise's picture and stats, on every method — same
kernels, only where the values land changed. The lumen-gpu suite
is whole green; the engine's denoise and lens tests pass with the
fused run in place.
