# Vera V4 · Character Foundry

From the source checkout, launch Vera with `./foundry` at the repository root. In the extracted Linux demo folder, run `./foundry-viewer`. Keep the executable beside the `characters` directory. This x86-64 build needs a Linux desktop with Vulkan graphics drivers, glibc, ALSA and udev. If the binary is incompatible with your system, build the source package with Cargo.

Drag with the left mouse button to orbit and scroll to zoom. Press **1–4** for neutral, blink, smile and jaw, or **Space** to cycle. Arrow keys turn and nod the head. **Q/E** tilt, **T** toggles looking around and **N** triggers a nod. Use `--vr` with an OpenXR runtime.

Open [the portrait pair](gallery/pair.jpg) for the offline Cycles renders or [the expression sheet](gallery/expressions.jpg) for the real-time viewer. The two renderers use different hair geometry. Some hair can intersect the head.

The fit uses GNM. Hair guides and rig data derive from the Lydia asset in Soulgem, with Peggyzone provenance. This package grants no additional rights to third-party assets.
