from pathlib import Path
import json
import struct

import numpy as np
from scipy.spatial import cKDTree
from scipy.ndimage import gaussian_filter1d

root = Path('out/work')
inputs = Path('pipeline/inputs')
data = np.load(inputs / 'rig.npz')
doc = json.loads((inputs / 'rig.json').read_text())
rig = doc['skins'][0]


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def transfer(points):
    coords = data['coords'].copy()
    x,y,z = coords.T
    low = np.clip((-y-.035)/.10,0,1)
    x *= 1-.19*low**2*(3-2*low)
    flare = np.clip((-y-.045)/.07,0,1)
    y -= .052*flare**2*np.clip((-x-.06)/.07,0,1)
    x -= .023*np.exp(-((y-.055)/.055)**2)*np.clip((x-.087)/.035,0,1)
    x += .017*flare**2*np.clip((x-.045)/.055,0,1)
    tree = cKDTree(coords)
    joints = data['joints']
    weights = data['weights']
    bones = []
    values = []
    for chunk in np.array_split(points, 32):
        d, idx = tree.query(chunk.reshape(-1,3), k=4)
        blend = weights[idx] / (.0005+d[:,:,None])**2
        dense = np.zeros((len(idx), len(rig['joints'])), 'f')
        np.add.at(dense, (np.arange(len(idx))[:,None,None], joints[idx]), blend)
        dense /= dense.sum(axis=1, keepdims=True)
        dense = gaussian_filter1d(dense.reshape(*chunk.shape[:2], -1), .85, axis=1).reshape(dense.shape)
        best = np.argpartition(dense, -4, axis=1)[:, -4:]
        w = np.take_along_axis(dense, best, axis=1)
        values.append(w / w.sum(axis=1, keepdims=True))
        bones.append(best)
    return np.vstack(bones).repeat(2,0).astype('u1'), np.vstack(values).repeat(2,0)


rng = np.random.default_rng(45)
groom = np.load(root/'groom.npz')
guides = groom['p']
selection = np.sort(rng.choice(len(guides), 12288, replace=False))

crown = np.flatnonzero(((guides[:,:,0]>.025) & (guides[:,:,0]<.055)
                        & (guides[:,:,1]>.154)).any(axis=1))
extra = rng.choice(crown, 480)
selection = np.r_[selection,extra]
steps = np.linspace(0,47,32).round().astype(int)
p = gaussian_filter1d(guides[selection][:,steps], .72, axis=1)
under = p[-len(extra):]
under[:,:,1] -= np.clip((under[:,:,1]-.121)/.027,0,1)*rng.uniform(.001,.015,(len(extra),1))
count, length = p.shape[:2]
tangent = unit(np.gradient(p,axis=1))
radial = p - np.array([0,.06,-.028])
radial[:,:,1] = np.maximum(radial[:,:,1],0)
across = unit(np.cross(tangent,radial))
normal = unit(np.cross(across,tangent))
t = np.linspace(0,1,length)
radius = groom['r'][selection,None,None] * 5.4 * (1-.93*t**3)[None,:,None]
offset = across*radius
positions = np.stack([p-offset,p+offset],axis=2).reshape(-1,3)
normals = normal.reshape(-1,3).repeat(2,axis=0)
joints, weights = transfer(p)

shade = rng.uniform(.32,1,(count,1,1))*(.82+.18*t)[None,:,None]
color = (shade*[.030,.021,.018]).reshape(-1,3).repeat(2,0)
starts = (np.arange(count)[:,None]*length+np.arange(length-1))*2
faces = (starts[:,:,None]+np.array([0,1,2,2,1,3])).reshape(-1)
assert np.isfinite(positions).all() and np.allclose(weights.sum(1),1)
assert faces.max() < len(positions) and joints.max() < len(rig['joints'])

buf = bytearray()
views, accessors = [], []


def append(array, kind, dtype='<f4', target: int | None = 34962, bounds=False):
    block = np.ascontiguousarray(array, dtype=dtype)
    view = dict(buffer=0, byteOffset=len(buf), byteLength=block.nbytes)
    if target:
        view['target'] = target
    acc = dict(bufferView=len(views), count=len(block), type=kind,
               componentType={'<f4':5126, 'u1':5121, '<u4':5125}[dtype])
    if bounds:
        acc.update(min=block.min(0).tolist(), max=block.max(0).tolist())
    views.append(view)
    accessors.append(acc)
    buf.extend(block.tobytes())
    buf.extend(bytes(-len(buf)%4))
    return len(accessors)-1


primitive = dict(attributes=dict(POSITION=append(positions,'VEC3',bounds=True),
                                 NORMAL=append(normals,'VEC3'),
                                 COLOR_0=append(color,'VEC3'),
                                 JOINTS_0=append(joints,'VEC4','u1'),
                                 WEIGHTS_0=append(weights,'VEC4')),
                 indices=append(faces,'SCALAR','<u4',34963), material=0)
rig['inverseBindMatrices'] = append(data['inverse'],'MAT4',target=None)

doc['nodes'][1] = {'name':'HairRoot'}
doc.update(meshes=[dict(name='VeraHair',primitives=[primitive])],
           materials=[dict(name='VeraHair',doubleSided=True,
                           pbrMetallicRoughness=dict(metallicFactor=0,roughnessFactor=.56))],
           buffers=[dict(byteLength=len(buf))], bufferViews=views, accessors=accessors)
for key in ('textures','images','samplers'):
    doc.pop(key,None)
header = json.dumps(doc,separators=(',',':')).encode()
header += b' '*(-len(header)%4)
with (root/'vera_hair.glb').open('wb') as f:
    f.write(struct.pack('<5I',0x46546C67,2,28+len(header)+len(buf),len(header),0x4e4f534a))
    f.write(header)
    f.write(struct.pack('<2I',len(buf),0x004e4942))
    f.write(buf)
print(count, 'ribbons,', len(faces)//3, 'triangles')
