# Build a portrait pipeline from a reference image

Start with a front portrait and end with a **front and three-quarter Cycles study**. The first exercise uses six points you mark on the photo. It adjusts the proportions of the bundled head while keeping the eyes, skin textures, hair and facial depth from Vera. You can run it using the source archive alone.

For a **new identity in both Cycles and the interactive viewer**, continue to [Build your own checkpoint](#build-your-own-checkpoint). That section describes the fitting, texture baking, grooming and GLB export stages you need to supply. The source archive starts after Vera's original fit. A single front image leaves the profile, ears behind hair and back of the head open to interpretation.

## Try a single reference

### 1. Set up a separate study

Use a fresh copy of the source repository. Commands run from its root in Bash. The exercise replaces files in `out/work/`. It leaves `characters/vera/` and `pipeline/inputs/` untouched. You need Python 3.12 and Blender with Cycles on your PATH. The tested Blender version is 5.3.1. Rust is only needed for the viewer or Linux binary packaging.

```bash
python3.12 -m venv .venv
.venv/bin/python -m pip install -r pipeline/requirements.txt
blender --version
mkdir -p refs/study out/study
./foundry render 8 512
cp out/work/pair.jpg out/study/baseline.jpg
```

Open `out/study/baseline.jpg`. Check that you have two portraits with visible eyes, hair and skin. For a quick check, the console should report 64,838 strands and 12,768 ribbons. Resolve any setup problems here before changing the head.

### 2. Choose the photo and mark six points

Use an image you have permission to work with. Pick a neutral expression, closed relaxed lips, both pupils visible, level gaze and even light. A close wide-angle selfie can exaggerate the nose. Prefer a portrait taken from farther away. Save an upright, full-resolution image as `refs/study/front.png`. Keep private references and derived overlays under the ignored `refs/` and `out/` directories.

Open the photo in an editor that shows pixel coordinates. Use the top left as the origin, with **x increasing right and y increasing down**. Left and right refer to the image as you see it. Measure pupil centers, the midpoint under the nose between the nostrils, both lip corners and the bottom of the chin.

![Six marked landmarks on the 512 pixel Vera preview](landmarks.jpg)

Create `refs/study/marks.json`. These example coordinates describe the **512 × 512 illustration** above. Replace them with coordinates from your own image at its actual resolution.

```json
{
  "eye_l": [206, 246],
  "eye_r": [311, 246],
  "nose": [257, 322],
  "mouth_l": [216, 363],
  "mouth_r": [298, 363],
  "chin": [256, 435]
}
```

For a repeatable control run, copy `out/work/portrait_00.png` to `refs/study/front.png` in a fresh study and use the example points as written. They should produce **0.00 mm** of movement. Then change the chin's y coordinate from 435 to 429. The chin should move slightly upward. Replace both files before fitting your own subject.

### 3. Inspect alignment before moving vertices

```bash
.venv/bin/python docs/fit_front.py refs/study/front.png refs/study/marks.json
```

Open `out/work/alignment.png`. The helper rotates, scales and translates your photo until the pupils match Vera's. Cyan rings show the template landmarks. Yellow dots show your aligned measurements. The pupil dots coincide by construction. Use the other four points to check placement. If one cheek is much wider or the nose leans to one side, check the head turn and landmark order first.

### 4. Apply the measurements and render

```bash
.venv/bin/python docs/fit_front.py refs/study/front.png refs/study/marks.json --apply
./pipeline/v4_render.sh 8 512
.venv/bin/python pipeline/v4_review.py
cp out/work/pair.jpg out/study/adjusted.jpg
cp out/work/mesh.npz out/study/mesh.npz
```

Compare `out/study/baseline.jpg` with `out/study/adjusted.jpg`. Look at the mouth width, nose-to-lip distance and chin. Check the 35° view for stretched lips or a crease under the chin. Each application starts from the original mesh, so you can correct the points and repeat without accumulating changes.

**Keep using the lower-level render command after applying the fit.** Both `./foundry prepare` and `./foundry render` copy the original mesh back into `out/work/`. To recover a saved adjustment, copy `out/study/mesh.npz` back to `out/work/mesh.npz` after preparing. To finish at 2K, run the following with your adjusted mesh in place.

```bash
./pipeline/v4_render.sh 256 2048
.venv/bin/python pipeline/v4_review.py
```

The finished files are `out/work/portrait_00.png` and `out/work/portrait_35.png`. The labels on the contact sheet still say V4. The outline scores measure distance from Vera's V2 silhouette. They cannot measure likeness to your subject.

### What the helper changes

[fit_front.py](fit_front.py) uses your **manual marks** for shape and the photo pixels for the overlay. It projects the neutral vertices with the bundled front studio camera, interpolates the measured offsets with smooth radial weights and applies 60% of the correction in the mesh's X/Y plane. It limits motion to 4 mm per vertex, holds the eye surfaces still and fades the effect toward the back. The same offsets go into all four expression arrays. Depth stays fixed. The limit is a guardrail for this exercise, not a measurement of real facial dimensions.

The helper assumes the shipped mesh, camera and gallery portrait. If you change the lens, head origin or crop, update the projection and template points together. It does not estimate skin color, identify hidden geometry or write an animated GLB. **`./foundry work` will still show the exported Vera head.**

## Build your own checkpoint

The rest of this guide describes how to replace Vera's inputs in a separate project. These stages require your own modeling tools or fitting code. Keep the fitted model, image measurements and export settings together so another person can repeat your work.

### Fit the camera and shape

1. Save a neutral front view as the anchor. Add a three-quarter view and a profile when available. A blink and a smile help test eyelids and mouth deformation. Record which images are observed and which were generated or painted. Reserve a real additional angle for validation when possible.
2. Choose a head with stable vertex order, UVs, separate eye surfaces and expression shapes. Vera's original workflow used a GNM V4 head with a shared identity across views. The fitting environment, weights and raw photographs are separate from this release. A manual alternative is to sculpt a compatible template against front and side camera backgrounds in Blender. Preserve vertex order and avoid remeshing.
3. Fit image scale, translation, head rotation and focal length before sculpting. Match pupil spacing, then check eyelid corners, nostrils, lip corners, jaw and chin. With a single view, keep uncertain depth close to the template. With several views, share the neutral shape and solve a separate camera and expression for each image.
4. Save the camera intrinsics, pose, crop transform, image size and landmark coordinates for each view. Render through those cameras and overlay the same landmarks. Record the median and 95th percentile of the 2D distances in pixels at a fixed resolution. Inspect the worst points. A low front-view score can coexist with an incorrect profile.
5. Transfer the neutral shape change to blink, smile and jaw on matching vertex indices. Correct lid closure, tooth clearance and lip contact by hand. For different topology, rebuild the masks and renderer selections below.

### Bake a texture that can be relit

Start with an unlit skin base. In Blender, keep the model's existing UV map as the destination. Create a second UV map projected from the matched camera, use it to sample the photo, and bake that color through an emission shader onto the destination UV texture. Keep the destination image node selected for the bake. Mask hair, lashes, eye whites, open mouth, hard shadows and specular highlights before blending the result.

For a coded baker, rasterize UV triangles, interpolate the corresponding surface positions, project them into each source camera and reject samples hidden behind the visible depth. Weight the remaining samples by viewing angle and mask confidence. Blend in linear RGB. Fill missing regions from other views or a neutral base. A mirrored cheek is an estimate. Inspect seams around the ears and jaw.

Keep pigmentation, fine height variation and roughness separate. Move a light across the face. If a highlight stays painted on one cheek, remove it from base color before tuning roughness. Check whether eyelashes are present both in the texture and as geometry.

### Match the Cycles input files

Use [the supplied inputs](../pipeline/inputs/) as a schema example. The current renderer expects mesh coordinates in meters, Y up and positive Z toward the front. It maps them to Blender as `(x, -z, y)`. The following dimensions describe the shipped head.

| File | Data to produce |
| --- | --- |
| `mesh.npz` | Float32 arrays `v_neutral`, `v_blink`, `v_smile`, `v_jaw`, each 17,821 × 3. Include `quads` (17,662 × 4), `quad_uv` (17,662 × 4 × 2), `quad_tile`, boolean `teeth` and `ears`, and upper lash vertex indices `lash_left_eye` and `lash_right_eye`. |
| `features.npz` | Per-vertex boolean `lip` mask and ordered lower lid indices `left_eye`, `right_eye`. Check the index order against the upper lashes. |
| `skin.png`, `left_eye.png`, `right_eye.png` | Color textures matching the destination UV layout. |
| `hair.png`, `relief.png` | Non-color maps for the skin shader's hair-region response and surface height. |
| `guides.npz` | Root-to-tip positions `p` shaped N × 48 × 3 and radii `r` shaped N, in meters. Subtract the eye-center origin plus `[0, -0.035, -0.05]` from head-space paths before saving. |
| `rig.json`, `rig.npz` | Hair skeleton and matching bind data. The shipped arrays are `coords`, `joints`, `weights` and `inverse`. Keep bone indices synchronized with the skeleton. |
| `outlines.npz` | Optional for rendering alone. The review script expects keys `00` and `35`, each a 2 × 280 array of left and right boundaries. Replace the V2 baseline with your approved silhouettes or adapt the review step. |

[render.py](../pipeline/render.py) selects skin on tile 1001, eyes and corneas on 1002–1005, teeth and gums on 1006, and tongue on 1007. It subtracts the tile offset from U. Check those selections before using a different UV layout. Inspect any candidate checkpoint with the following command.

```bash
.venv/bin/python - <<'PY'
from pathlib import Path
import numpy as np
for path in sorted(Path("pipeline/inputs").glob("*.npz")):
    with np.load(path, allow_pickle=False) as arrays:
        for name, data in arrays.items():
            print(path.name, name, data.shape, data.dtype)
PY
```

### Calibrate skin and hair

Start a new subject with `gain` set to `[1, 1, 1]` in [settings.json](../pipeline/settings.json). Match lighting and exposure first. Sample the same unobstructed cheek and nose areas in aligned, ungraded images. Exclude highlights, eyes and lips. For each linear RGB channel, Vera's trial used the median reference-to-render ratio with a denominator floor of 0.03. Multiply the current gain by that ratio raised to 0.65 and clamp the result to 0.78–1.24. These bounds were chosen for Vera. Re-render and compare mean CIE76 color distance on the fixed regions. Keep a change only if it also looks plausible under a second light or improves a second matched view.

When using the temporary mesh from the exercise, save it before preparing new settings and restore it afterward. The studio grade uses a separate BGR background, a shadow curve, glow and grain. Keep those fixed while judging skin.

Fit the main hair silhouette with a few large locks first. Check the part, hairline and shoulder contact from several angles before adding fine fibers. [v4_groom.py](../pipeline/v4_groom.py) adds 5,400 companions. [v4_hair.py](../pipeline/v4_hair.py) samples 12,288 ribbons plus 480 around Vera's part. Its crown selection and rig offsets are specific to this style. Adjust those regions and sample counts for a different groom. An empty crown selection or too few paths will stop sampling.

### Export the interactive version

The live model is a separate deliverable. [v4_groom.py](../pipeline/v4_groom.py) copies the existing head, camera, skin map and collision grids from `characters/vera/assets/`. The current pipeline regenerates the hair GLB. To test your own head, assemble a separate directory such as `out/my-character/` with all of the following files.

| Asset | Viewer expectations |
| --- | --- |
| `vera.glb` | Export the fitted head in meters with embedded textures, a material named `skin`, and morph targets ordered blink, smile, jaw. Match the demo's head origin and bone names including `rig_neck`, `rig_head`, `rig_left_eye` and `rig_right_eye`. |
| `vera_hair.glb` | Skinned ribbons with corresponding inverse bind matrices and `swing_` and `bang_` joint chains. Test the rest pose before motion. |
| `skin_orm.png`, `skin_gain.txt` | Linear material data with roughness in green and metallic in blue, plus three comma-separated linear RGB multipliers. |
| `camera.txt` | For photo mode, 13 whitespace-separated numbers giving position, three rotation matrix columns and vertical field of view in radians. |
| `skin_sdf.bin` | Recompute signed distance fields for shoulders then head. Each grid stores three little-endian uint32 dimensions, three float32 origin coordinates, float32 cell size and float32 distances with Z varying fastest. See [skin.rs](../viewer/src/skin.rs). |

```bash
VERA_HEAD_DIR="$PWD/out/my-character" ./foundry
```

Try neutral, blink, smile and jaw with keys 1–4. Turn and nod the head. Check lashes, teeth, hair intersections and shoulder clearance. The packaged tests target Vera and the legacy hair cards. Add checks for your own model before treating it as a release.

### Save a reproducible release

Keep the source images private unless you intend to distribute them. Record the camera settings, topology version, landmark file, color gains, groom seed, Blender version and approved comparison frames. In a separate fork, replace the approved assets and gallery, update the input checkpoint and review the explicit file list in [package.sh](../pipeline/package.sh). Run `./foundry package` and test an extracted copy. The packaging command ships the approved snapshot and included inputs. It skips exploratory files under `out/` and `refs/`.
