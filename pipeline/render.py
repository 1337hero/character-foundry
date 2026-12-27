import os
import bpy, sys, math, numpy as np
from mathutils import Vector
sys.path.insert(0, os.path.dirname(__file__))
import human_v2, human_v3, portrait
from blender_types import area_light, camera_data, connect, image_node, new_node, set_curve_points, set_input, shader_tree
a = sys.argv[sys.argv.index('--')+1:]; ex, out = a[0], a[1]; spp = int(a[2]) if len(a) > 2 else 48; res = int(a[3]) if len(a) > 3 else 1024
angs = [float(x) for x in a[4].split(',')] if len(a) > 4 else [0, 38, 80]
mode = a[5] if len(a) > 5 else 'strands'
v3 = mode == 'h1' and a[6:7] == ['v3']
v2 = v3 or mode == 'h1' and a[6:7] == ['v2']
hair_on = mode != 'bald'
D = os.environ['H1_OUTPUT']+'/' if v3 else 'out/head/'; m = np.load(D+'mesh.npz')
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
V = m['v_'+ex]; Vb = np.stack([V[:, 0], -V[:, 2], V[:, 1]], 1); V0 = m['v_neutral']; Q, U, Tl = m['quads'], m['quad_uv'], m['quad_tile']; teeth = m['teeth']
reference = v3 and a[7:8] == ['reference']
if reference:
    V = np.load(D+'fit/expressions.npy')[int(angs[0])-1]
    Vb = np.stack([V[:,0],-V[:,2],V[:,1]],1)
def mat(n, img=None, col=(1, 1, 1), rough=.5, sss=0., rad=(1, .35, .2), trans=0., coat=0., spec=.5, bump=0.):
    M = bpy.data.materials.new(n); M.use_nodes = True; t = shader_tree(M); b = t.nodes['Principled BSDF']
    for socket, value in (('Base Color', (*col, 1)), ('Roughness', rough), ('Subsurface Weight', sss), ('Subsurface Radius', rad),
                          ('Subsurface Scale', .003), ('Transmission Weight', trans), ('Coat Weight', coat), ('Coat Roughness', .03),
                          ('Specular IOR Level', spec)):
        set_input(b, socket, value)
    if img:
        x = image_node(t, D+img); connect(t, x, 0, b, 'Base Color')
    if bump:
        nz = new_node(t, bpy.types.ShaderNodeTexNoise); set_input(nz, 'Scale', 1400); set_input(nz, 'Detail', 3)
        tc = new_node(t, bpy.types.ShaderNodeTexCoord); connect(t, tc, 'Object', nz, 'Vector')
        bp = new_node(t, bpy.types.ShaderNodeBump); set_input(bp, 'Strength', bump); set_input(bp, 'Distance', .0002)
        connect(t, nz, 0, bp, 'Height'); connect(t, bp, 0, b, 'Normal')
    return M
def part(name, sel, mt, off, sub=2):
    q = Q[sel]; ids, inv = np.unique(q, return_inverse=True); inv = inv.reshape(-1, 4)
    me = bpy.data.meshes.new(name); me.from_pydata(Vb[ids].tolist(), [], inv.tolist()); uv = me.uv_layers.new(); w = U[sel].copy(); w[..., 0] -= off
    uv.data.foreach_set('uv', w.reshape(-1).astype(np.float32)); me.polygons.foreach_set('use_smooth', [True]*len(me.polygons))
    o = bpy.data.objects.new(name, me); sc.collection.objects.link(o); me.materials.append(mt)
    if sub: s = o.modifiers.new('s', 'SUBSURF'); assert isinstance(s, bpy.types.SubsurfModifier); s.levels = s.render_levels = sub
    return o
sm = mat('skin', 'skin.png', rough=.5, sss=.15, spec=.35); t = shader_tree(sm); hx = image_node(t, D+'hair.png', color=False)
for sock, lo, hi in (('Roughness', .46, .8), ('Specular IOR Level', .4, .12)):
    mr = new_node(t, bpy.types.ShaderNodeMapRange); set_input(mr, 3, lo); set_input(mr, 4, hi); connect(t, hx, 0, mr, 0); connect(t, mr, 0, t.nodes['Principled BSDF'], sock)
rl = image_node(t, D+'relief.png', color=False)
bp = new_node(t, bpy.types.ShaderNodeBump); set_input(bp, 'Strength', .6); set_input(bp, 'Distance', .0006); connect(t, rl, 0, bp, 'Height'); connect(t, bp, 0, t.nodes['Principled BSDF'], 'Normal')
skin_object = part('skin', Tl == 1001, sm, 0)
hb = None
if hair_on:
    groom = D + 'hair_strands.npz'
    if mode == 'h1':
        groom = os.path.join(os.getenv('H1_OUTPUT', D + '../h1'), 'groom.npz')
    elif mode == 'portrait':
        groom = D + '../portrait/groom.npz'
    h = np.load(groom)
    hp = h['p']
    if mode in ('portrait', 'h1'):
        eyes0 = V0[np.unique(Q[(Tl == 1002) | (Tl == 1004)])].mean(0)
        hp += eyes0 + np.array([0, -.035, -.05])
    hv = bpy.data.hair_curves.new('hair'); hv.add_curves([hp.shape[1]]*len(hp)); fl = hp.reshape(-1, 3); fl = np.stack([fl[:, 0], -fl[:, 2], fl[:, 1]], 1)
    taper = np.linspace(1, .55, hp.shape[1]); set_curve_points(hv, fl, h['r'][:, None]*taper)
    hm = bpy.data.materials.new('hair'); hm.use_nodes = True; ht = shader_tree(hm); hb = new_node(ht, bpy.types.ShaderNodeBsdfHairPrincipled); hb.parametrization = 'MELANIN'
    for socket, value in (('Melanin', .93), ('Melanin Redness', .35), ('Roughness', .32), ('Radial Roughness', .4), ('Random Color', .25)):
        set_input(hb, socket, value)
    connect(ht, hb, 0, ht.nodes['Material Output'], 0); hv.materials.append(hm); sc.collection.objects.link(bpy.data.objects.new('hair', hv))
lm = mat('lash', col=(.008, .006, .005), rough=.5); rng = np.random.default_rng(5)
for sd in (() if v2 else ('left_eye', 'right_eye')):
    k = m['lash_'+sd]; P = Vb[k]; s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; c = Vb[np.unique(Q[Tl == (1002 if sd == 'left_eye' else 1004)])].mean(0)
    cu = bpy.data.curves.new('lash', 'CURVE'); cu.dimensions = '3D'; cu.bevel_depth = .000125 if mode == 'h1' else .00009; cu.bevel_resolution = 1; ou = np.sign(c[0])
    for f in np.sort(rng.uniform(.06, .97, 110)):
        r = np.array([np.interp(f*s[-1], s, P[:, i]) for i in range(3)]); n = r-c; n /= np.linalg.norm(n); lat = (r[0]-c[0])/.014
        dr = np.array([lat*.55+rng.normal(0, .08), -1., -.12+rng.normal(0, .06)]); dr /= np.linalg.norm(dr); L = .0075*rng.uniform(.7, 1.1)*(1+.25*lat*ou)
        sp = cu.splines.new('POLY'); sp.points.add(5)
        for j in range(6): h = j/5; sp.points[j].co = (*(r+dr*L*h+np.array([0, 0, 1])*L*.75*h*h), 1); sp.points[j].radius = 1-.85*h
    o = bpy.data.objects.new('lash', cu); sc.collection.objects.link(o); cu.materials.append(lm)
for s, t in (('left_eye', 1002), ('right_eye', 1004)):
    part(s, Tl == t, mat(s, s+'.png', rough=.5, sss=.05, spec=.2), t-1001)
    c = mat(s+'c', rough=.0, trans=1.); set_input(shader_tree(c).nodes['Principled BSDF'], 'IOR', 1.34)
    o = part(s+'c', Tl == t+1, c, t-1000); o.visible_shadow = False
tt = teeth[Q].all(1); part('teeth', (Tl == 1006) & tt, mat('teeth', col=(.72, .64, .52), rough=.22, sss=.2, coat=.4), 5)
part('gums', (Tl == 1006) & ~tt, mat('gums', col=(.42, .13, .12), rough=.25, coat=.5), 5); part('tongue', Tl == 1007, mat('tongue', col=(.42, .14, .13), rough=.3, sss=.2), 6)
b0 = np.stack([V0[:, 0], -V0[:, 2], V0[:, 1]], 1); eyes = b0[np.unique(Q[(Tl == 1002) | (Tl == 1004)])].mean(0); ctr = Vector((eyes[0], eyes[1]+.05, eyes[2]-.035))
def light(n, az, el, dist, size, pw, col):
    o = bpy.data.objects.new(n, bpy.data.lights.new(n, 'AREA')); l = area_light(o); l.size = size; l.energy = pw; l.color = col; sc.collection.objects.link(o)
    az, el = math.radians(az), math.radians(el); o.location = ctr+Vector((math.sin(az)*math.cos(el), -math.cos(az)*math.cos(el), math.sin(el)))*dist; o.rotation_euler = (ctr-o.location).to_track_quat('-Z', 'Y').to_euler()
light('key', -35, 35, 1.3, .7, 13, (1, .98, .96)); light('fill', 50, 5, 1.5, 1.2, 5, (.9, .95, 1)); light('rim', 160, 35, 1.2, .6, 2.5, (1, 1, 1))
w = bpy.data.worlds.new('w'); w.use_nodes = True; background = shader_tree(w).nodes['Background']; set_input(background, 0, (.53, .53, .53, 1)); set_input(background, 1, .5); sc.world = w
cam = bpy.data.objects.new('c', bpy.data.cameras.new('c')); sc.collection.objects.link(cam); sc.camera = cam; camera_data(cam).lens = 85
sc.render.engine = 'CYCLES'; sc.cycles.samples = spp; sc.cycles.use_denoising = True; sc.render.resolution_x = sc.render.resolution_y = res; sc.view_settings.view_transform = 'Standard'
sc.render.threads_mode = 'FIXED'; sc.render.threads = 6
if mode in ('portrait', 'h1'):
    if v2:
        human_v2.apply(sc, skin_object, sm, lm, Vb, Q, Tl, m, D if v3 else os.path.dirname(out))
    if v3:
        human_v3.detail(sc, skin_object, sm, rl)
        if os.getenv("VERA_SKIN_GAIN"):
            human_v3.tint(sm, tuple(map(float, os.environ["VERA_SKIN_GAIN"].split(","))))
    ctr = portrait.setup(sc, cam, ctr, sm, hb)
    if mode == 'h1':
        ctr = portrait.h1_setup(sc, cam, ctr, hb)
if v3 and len(a)>7 and a[7] in ('day','warm','side'):
    human_v3.lights(a[7],ctr)
for ang in angs:
    r = math.radians(ang)
    distance, elevation = (1.18, .115) if mode == "h1" else (.82, .02)
    cam.location = ctr+Vector((-math.sin(r), -math.cos(r), elevation))*distance; cam.rotation_euler = (ctr-cam.location).to_track_quat('-Z', 'Y').to_euler()
    if reference:
        human_v3.reference_camera(cam,D,int(ang)-1)
    sc.render.filepath = f'{out}_{int(ang):02d}.png'; bpy.ops.render.render(write_still=True)
