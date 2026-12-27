import json
from pathlib import Path
import shutil

import numpy as np
from scipy.interpolate import CubicSpline

inputs = Path('pipeline/inputs')
out = Path('out/work')
out.mkdir(parents=True, exist_ok=True)
for name in ('mesh.npz', 'skin.png', 'hair.png', 'relief.png', 'features.npz',
             'left_eye.png', 'right_eye.png'):
    shutil.copyfile(inputs / name, out / name)
for name in ('vera.glb', 'camera.txt', 'skin_sdf.bin', 'skin_orm.png'):
    shutil.copyfile(Path('characters/vera/assets') / name, out / name)

base = np.load(inputs / 'guides.npz')
p, r = base['p'], base['r']
rng = np.random.default_rng(401)
count = 5400
parents = rng.choice(len(p), count, replace=False)
t = np.linspace(0, 1, p.shape[1])
offset = CubicSpline(np.linspace(0, 1, 7), rng.normal(size=(count, 7, 3)), axis=1)(t)
spread = rng.uniform(.00045, .00155, count)
spread[:360] *= 2.5
offset *= (spread[:, None] * np.sqrt(t)[None, :])[:, :, None]
scale = np.minimum(1, .0045 / np.maximum(np.linalg.norm(offset, axis=2), 1e-9))
loose = p[parents] + (offset * scale[:, :, None]).astype('f')
all_p = np.concatenate([p, loose])
all_r = np.r_[r, rng.uniform(.000014, .000026, count)]
assert np.isfinite(all_p).all() and np.array_equal(p, all_p[:len(p)])
np.savez(out / 'groom.npz', p=all_p, r=all_r)
gain = json.loads(Path('pipeline/settings.json').read_text())['gain']
(out / 'skin_gain.txt').write_text(','.join(map(str, gain))+'\n')
print(f'{len(p)} V2 strands + {count} fine fibers = {len(all_p)}')
