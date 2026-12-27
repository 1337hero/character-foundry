from pathlib import Path

import bpy
import numpy as np

from blender_types import shader_tree


def curve(scene, name, material, radius):
    data = bpy.data.curves.new(name, 'CURVE')
    data.dimensions = '3D'
    data.bevel_depth = radius
    data.bevel_resolution = 2
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    data.materials.append(material)
    return data


def strand(data, points, widths):
    spline = data.splines.new('NURBS')
    spline.points.add(len(points)-1)
    for p, xyz, width in zip(spline.points, points, widths):
        p.co = (*xyz, 1)
        p.radius = width
    spline.order_u = 4
    spline.use_endpoint_u = True


def lashes(scene, line, sign, upper, material, rng):
    lengths = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    data = curve(scene, 'Upper lashes' if upper else 'Lower lashes', material,
                 .000098 if upper else .000048)
    t = np.linspace(0, 1, 8)

    for f in np.linspace(.12 if upper else .22, .96, 43 if upper else 24):
        f += rng.normal(0, .006)
        curl = rng.uniform(.52, .91) if upper else rng.uniform(.38, .62)
        length = (.0077 if upper else .0036)*(.65 + .45*np.sin(2.45*f))*rng.uniform(.78, 1.16)
        for offset in range(rng.integers(2, 5) if upper else rng.integers(1, 4)):
            root = np.array([np.interp((f+offset*.004)*lengths[-1], lengths, p) for p in line.T])
            root += [0, -.00018, .00012 if upper else -.00028]
            sweep = sign*(.88*f-.29 + rng.normal(0, .105))
            z = (curl*t*t-.08*t if upper else -.58*t-curl*t*t)
            delta = np.stack([sweep*t, -t+.21*t*t, z], axis=1)
            points = root+delta*length*rng.uniform(.82, 1.08)
            strand(data, points, (1-.96*t**1.4)*rng.uniform(.76, 1.16))


def skin_detail(obj, mat, lip):
    mesh = obj.data
    xyz = np.empty(3*len(mesh.vertices), 'f')
    mesh.vertices.foreach_get('co', xyz)
    x, y, z = xyz.reshape(-1, 3).T*1000
    nose = np.exp(-(x/17)**2-((z-280)/26)**2)
    brow = np.exp(-(x/40)**2-((z-337)/23)**2)
    cheek = np.exp(-((abs(x)-36)/21)**2-((z-277)/17)**2)
    face = np.clip((-y-70)/28, 0, 1)
    tree = mat.node_tree
    shader = tree.nodes['Principled BSDF']
    for name, weight in [('shine', face*(.093*nose+.045*brow+.035*cheek)+.105*lip),
                         ('pores', face*(.055+.14*cheek+.08*nose)*(1-.8*lip))]:
        attr = mesh.attributes.new(name, 'FLOAT', 'POINT')
        attr.data.foreach_set('value', weight.astype('f'))
        node = tree.nodes.new('ShaderNodeAttribute')
        node.attribute_name = name
        if name == 'shine':
            rough = shader.inputs['Roughness']
            subtract = tree.nodes.new('ShaderNodeMath')
            subtract.operation = 'SUBTRACT'
            tree.links.new(rough.links[0].from_socket, subtract.inputs[0])
            tree.links.new(node.outputs['Fac'], subtract.inputs[1])
            tree.links.new(subtract.outputs[0], rough)
        else:
            tex = tree.nodes.new('ShaderNodeTexCoord')
            noise = tree.nodes.new('ShaderNodeTexNoise')
            noise.inputs['Scale'].default_value = 2350
            noise.inputs['Detail'].default_value = 2
            tree.links.new(tex.outputs['Object'], noise.inputs['Vector'])
            bump = tree.nodes.new('ShaderNodeBump')
            bump.inputs['Distance'].default_value = .000095
            normal = shader.inputs['Normal']
            tree.links.new(normal.links[0].from_socket, bump.inputs['Normal'])
            tree.links.new(node.outputs['Fac'], bump.inputs['Strength'])
            tree.links.new(noise.outputs['Fac'], bump.inputs['Height'])
            tree.links.new(bump.outputs[0], normal)


def apply(scene, obj, skin, lash, vertices, quads, tiles, mesh, directory):
    directory = Path(directory)
    features = np.load(directory / 'features.npz')
    skin_detail(obj, skin, features['lip'][np.unique(quads[tiles == 1001])])
    rng = np.random.default_rng(112)
    for side in ('left_eye', 'right_eye'):
        image = next(n for n in shader_tree(bpy.data.materials[side]).nodes
                     if isinstance(n, bpy.types.ShaderNodeTexImage))
        image.image = bpy.data.images.load(str(directory / (side+'.png')), check_existing=False)
        lower = vertices[features[side]]
        sign = np.sign(lower[:, 0].mean())
        upper = vertices[mesh['lash_'+side]]
        upper = upper[np.argsort(sign*upper[:, 0])]
        lashes(scene, upper, sign, True, lash, rng)
        lashes(scene, lower, sign, False, lash, rng)
        cornea = bpy.data.materials[side+'c']
        wet = curve(scene, 'Tear film', cornea, .00016)
        bpy.data.objects[wet.name].visible_shadow = False
        strand(wet, lower+[0, -.00017, .00011], np.sin(np.linspace(0, np.pi, len(lower)))**.5)
