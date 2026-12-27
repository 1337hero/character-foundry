#!/usr/bin/env bash
# Only include known deliverables, even when run in a long-lived workspace.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p dist
assets=(characters/vera/README.md characters/vera/assets/{camera.txt,skin_gain.txt,skin_orm.png,skin_sdf.bin,vera.glb,vera_hair.glb}
        characters/vera/gallery/{expressions.jpg,neutral_00.png,neutral_38.png,pair.jpg,portrait_00.png,portrait_35.png,turn.jpg})
source=(.gitignore README.md docs/reference-guide.md docs/fit_front.py docs/landmarks.jpg pyrightconfig.json foundry vera v4_live.sh "${assets[@]}"
        viewer/Cargo.{toml,lock} viewer/src/*.rs viewer/studio/*.rgba16f
        viewer/tests/fixtures/{skin_sdf.bin,vera_hair.glb}
        pipeline/*.py pipeline/*.sh pipeline/settings.json pipeline/requirements{,-dev}.txt
        pipeline/inputs/{features.npz,guides.npz,hair.png,left_eye.png,mesh.npz,outlines.npz,relief.png,rig.json,rig.npz,right_eye.png,skin.png})
for path in "${source[@]}"; do
    [[ -f "$path" && ! -L "$path" ]] || { echo "Expected a file at $path" >&2; exit 1; }
done
archive=(tar --owner=0 --group=0 --numeric-owner)
"${archive[@]}" --transform='s,^,character-foundry/,' -czf dist/character-foundry-source.tar.gz "${source[@]}"
if [[ $(uname -sm) == "Linux x86_64" ]]; then
    cargo build --locked --manifest-path viewer/Cargo.toml
    mkdir -p dist/character-foundry-demo
    strip -o dist/character-foundry-demo/foundry-viewer "${CARGO_TARGET_DIR:-viewer/target}/debug/foundry-viewer"
    "${archive[@]}" --transform='s,^,character-foundry-demo/,' -czf dist/character-foundry-demo-linux-x86_64.tar.gz \
        "${assets[@]}" -C dist/character-foundry-demo foundry-viewer
fi
