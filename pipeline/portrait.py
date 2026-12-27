"""Studio setup for render.py's portrait mode."""
import bpy
from mathutils import Vector


def setup(scene, camera, center, skin, hair):
    hair.inputs['Melanin'].default_value = .82
    hair.inputs['Random Color'].default_value = .38
    hair.inputs['Roughness'].default_value = .25
    skin.node_tree.nodes['Principled BSDF'].inputs['Subsurface Weight'].default_value = .26
    scene.render.threads = 24
    scene.cycles.max_bounces = 7
    for name, offset, size, power, color in [
        ('key', (-.52, -.84, .64), .75, 8, (1, .97, .94)),
        ('fill', (.65, -.76, .26), .95, 4, (.95, .97, 1)),
        ('rim', (.35, .35, .85), .50, 4, (1, .97, .95)),
    ]:
        lamp = bpy.data.objects[name]
        lamp.location = center + Vector(offset)
        lamp.rotation_euler = (center-lamp.location).to_track_quat('-Z', 'Y').to_euler()
        lamp.data.size = size
        lamp.data.energy = power
        lamp.data.color = color
    background = scene.world.node_tree.nodes['Background']
    background.inputs[0].default_value = (.52, .50, .55, 1)
    camera.data.lens = 97
    return center + Vector((0, 0, .028))


def h1_setup(scene, camera, center, hair):
    cycles = scene.cycles
    cycles.device = 'CPU'
    cycles.max_bounces = 12
    cycles.transparent_max_bounces = 64
    cycles.use_adaptive_sampling = True
    cycles.adaptive_threshold = .012
    cycles.denoiser = 'OPENIMAGEDENOISE'
    cycles.denoising_input_passes = 'RGB_ALBEDO_NORMAL'
    hair.inputs['Melanin'].default_value = .98
    hair.inputs['Random Color'].default_value = .13
    hair.inputs['Melanin Redness'].default_value = .12
    hair.inputs['Roughness'].default_value = .31
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = 'RGBA'
    camera.data.lens = 141
    return center + Vector((-.001, 0, -.006))
