import bpy
import numpy as np
from mathutils import Vector

from blender_types import area_light, set_curve_points


def detail(scene, obj, material, height):
    material.displacement_method = 'BOTH'
    tree = material.node_tree
    disp = tree.nodes.new('ShaderNodeDisplacement')
    disp.inputs['Scale'].default_value = .00026
    tree.links.new(height.outputs['Color'], disp.inputs['Height'])
    tree.links.new(disp.outputs[0], tree.nodes['Material Output'].inputs['Displacement'])
    obj.modifiers[0].levels = 2
    obj.modifiers[0].render_levels = 3
    mesh = obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).data
    vertices = np.empty(len(mesh.vertices)*3,'f')
    mesh.vertices.foreach_get('co',vertices)
    faces = np.empty(len(mesh.polygons)*4,'i')
    mesh.loops.foreach_get('vertex_index',faces)
    faces = faces.reshape(-1,4)
    p = vertices.reshape(-1,3)[faces]
    x,y,z = p.mean(1).T
    keep = (abs(x)>.023)&(abs(x)<.066)&(z>.213)&(z<.288)&(y<-.071)
    quads = p[keep]
    tri = np.concatenate([quads[:,[0,1,2]],quads[:,[2,3,0]]])
    normal = np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0])
    area = np.linalg.norm(normal,axis=1)
    rng = np.random.default_rng(8)
    count = 16000
    ix = rng.choice(len(tri),count,p=area/area.sum())
    roots = (tri[ix]*rng.dirichlet([1]*3,count)[...,None]).sum(1)
    n = normal[ix]/area[ix,None]
    down = [0,0,-1]+n*n[:,2:]+rng.normal(0,.12,n.shape)
    t = np.linspace(0,1,4)[None,:,None]
    length = rng.uniform(.00034,.00125,(count,1,1))
    pts = roots[:,None]+length*(n[:,None]*(.75*t-.38*t*t)+down[:,None]*t)-n[:,None]*.000045
    data = bpy.data.hair_curves.new('Vellus')
    data.add_curves([4]*count)
    set_curve_points(data, pts, np.tile([9,8,5,1],count).astype('f')*1e-6)
    mat = bpy.data.materials.new('Vellus')
    mat.diffuse_color = (.32,.18,.10,1)  # pyright: ignore[reportAttributeAccessIssue]
    data.materials.append(mat)
    scene.collection.objects.link(bpy.data.objects.new('Vellus',data))


def lights(name, center):
    setups = {
        'day': [((-.85,-.61,.53),1.35,14,(.85,.93,1)), ((.6,-.8,.15),1,2,(1,1,1))],
        'warm': [((.58,-.82,.49),.65,9,(1,.65,.38)), ((-.6,-.8,.1),1,2,(1,.85,.65))],
        'side': [((-.93,-.26,.22),.42,12,(1,.93,.85)), ((.6,-.8,.15),1,.45,(.6,.75,1))]
    }
    for key, (offset, size, power, color) in zip(('key','fill'),setups[name]):
        lamp = bpy.data.objects[key]
        lamp.location = center+Vector(offset)
        lamp.rotation_euler = (center-lamp.location).to_track_quat('-Z','Y').to_euler()
        light = area_light(lamp)
        light.size, light.energy, light.color = size, power, color


def reference_camera(camera, directory, index):
    import json
    from mathutils import Matrix
    from pathlib import Path
    fit = json.loads((Path(directory)/'fit/report.json').read_text())['cameras'][index]
    k = np.array(fit['K'])
    basis = np.array([[1,0,0],[0,0,-1],[0,1,0]])
    r = basis@np.array(fit['R'])
    camera.location = Vector((-r@np.array(fit['t'])).tolist())
    camera.rotation_euler = Matrix((r@np.diag([1,-1,-1])).tolist()).to_euler()
    camera.data.lens = k[0,0]*camera.data.sensor_width/400
    camera.data.shift_x = (511-k[0,2])/400
    camera.data.shift_y = (k[1,2]-200)/400


def tint(material, rgb):
    tree = material.node_tree
    base = tree.nodes['Principled BSDF'].inputs['Base Color']
    multiply = tree.nodes.new('ShaderNodeVectorMath')
    multiply.operation = 'MULTIPLY'
    multiply.inputs[1].default_value = rgb
    tree.links.new(base.links[0].from_socket, multiply.inputs[0])
    tree.links.new(multiply.outputs[0], base)
