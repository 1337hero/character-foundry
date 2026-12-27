"""Small, front-view proportion study for the bundled 512 px studio camera."""
import argparse
import json
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageOps

# Pixel centers on the unmodified front preview, in image-left to image-right order.
NAMES = ("eye_l", "eye_r", "nose", "mouth_l", "mouth_r", "chin")
BASE = np.array([[206, 246], [311, 246], [257, 322], [216, 363], [298, 363], [256, 435]], float)
WORK = Path("out/work")


def align(photo: Path, marks: Path) -> np.ndarray:
    with Image.open(photo) as im:
        rgb = np.asarray(ImageOps.exif_transpose(im).convert("RGB"))
    values = json.loads(marks.read_text())
    points = np.array([values[name] for name in NAMES], float)
    if points.shape != BASE.shape or not np.isfinite(points).all() or (
        (points < 0) | (points >= rgb.shape[1::-1])
    ).any():
        raise ValueError("Use six [x, y] points inside the upright image")
    dx, dy = points[1] - points[0]
    if dx < 10 or abs(dy) > dx:
        raise ValueError("Mark the image-left pupil first and use an upright portrait")
    # A similarity transform removes image translation, scale and roll.
    matrix = np.array([[dx, dy], [-dy, dx]]) * (BASE[1, 0] - BASE[0, 0]) / (dx*dx + dy*dy)
    shift = BASE[0] - matrix @ points[0]
    aligned = cv2.warpAffine(rgb, np.column_stack((matrix, shift)), (512, 512))
    target = points @ matrix.T + shift
    with Image.open("characters/vera/gallery/portrait_00.png") as im:
        preview = im.convert("RGB").resize((512, 512), Image.Resampling.LANCZOS)
    overlay = np.array(Image.blend(preview, Image.fromarray(aligned), 0.5))
    for a, b in zip(BASE, target):
        cv2.circle(overlay, tuple(a.astype(int)), 5, (0, 230, 255), 1)
        cv2.circle(overlay, tuple(np.rint(b).astype(int)), 2, (255, 195, 30), -1)
    Image.fromarray(overlay).save(WORK / "alignment.png")
    return target


def deform(target: np.ndarray) -> None:
    with np.load("pipeline/inputs/mesh.npz") as source:
        mesh = dict(source)
    v = mesh["v_neutral"]
    eye_faces = np.isin(mesh["quad_tile"], [1002, 1004])
    eyes = v[np.unique(mesh["quads"][eye_faces])].mean(axis=0)
    # In mesh axes, +Y is up and +Z points toward the front camera.
    # Mirror render.py and portrait.py (square frame, 141 mm lens).
    center = eyes + [-.001, -.013, -.05]
    back = np.array([0., .115, 1.])
    relative = v - (center + 1.18 * back)
    back /= np.linalg.norm(back)
    right = np.array([1., 0., 0.])
    up = np.cross(back, right)
    scale = (512 * 141 / 36) / (-relative @ back)
    projected = 256 + (relative @ np.stack([right, -up]).T) * scale[:, None]

    # Interpolate sparse image offsets smoothly. Fade through the sides and
    # back of the head, pin the eyes and limit the first pass to 4 mm.
    def kernel(points: np.ndarray) -> np.ndarray:
        squared = ((points[:, None] - BASE) ** 2).sum(axis=2)
        return np.exp(-squared / (2 * 32**2))

    weights = np.linalg.solve(kernel(BASE) + .01 * np.eye(len(BASE)), target - BASE)
    move = .6 * (kernel(projected) @ weights) / scale[:, None]
    move[:, 1] *= -1
    move *= np.clip((v[:, 2:3] - eyes[2] + .06) / .05, 0, 1)
    move *= .004 / np.maximum(.004, np.linalg.norm(move, axis=1, keepdims=True))
    move[np.unique(mesh["quads"][np.isin(mesh["quad_tile"], [1002, 1003, 1004, 1005])])] = 0
    for expression in ("neutral", "blink", "smile", "jaw"):
        mesh["v_" + expression][:, :2] += move
    np.savez(WORK / "mesh.npz", **mesh)
    print(f"Maximum vertex movement {1000 * np.linalg.norm(move, axis=1).max():.2f} mm")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("photo", type=Path)
    parser.add_argument("marks", type=Path)
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    if not (WORK / "groom.npz").is_file():
        parser.error("Run ./foundry prepare before fitting")
    target = align(args.photo, args.marks)
    print("Inspect out/work/alignment.png")
    if args.apply:
        deform(target)
