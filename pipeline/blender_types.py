from collections.abc import Sequence

import bpy
import numpy as np


def shader_tree(owner: bpy.types.Material | bpy.types.World) -> bpy.types.ShaderNodeTree:
    tree = owner.node_tree
    assert isinstance(tree, bpy.types.ShaderNodeTree)
    return tree


def new_node[N: bpy.types.Node](tree: bpy.types.ShaderNodeTree, kind: type[N]) -> N:
    node = tree.nodes.new(kind.__name__)
    assert isinstance(node, kind)
    return node


def set_input(node: bpy.types.Node, socket: str | int, value: float | Sequence[float]) -> None:
    setattr(node.inputs[socket], 'default_value', value)


def connect(tree: bpy.types.ShaderNodeTree, source: bpy.types.Node, output: str | int,
            target: bpy.types.Node, socket: str | int) -> None:
    tree.links.new(source.outputs[output], target.inputs[socket])


def image_node(tree: bpy.types.ShaderNodeTree, path: str, *, color: bool = True) -> bpy.types.ShaderNodeTexImage:
    node = new_node(tree, bpy.types.ShaderNodeTexImage)
    image = bpy.data.images.load(path)
    if not color:
        settings = image.colorspace_settings
        assert settings is not None
        settings.name = 'Non-Color'  # pyright: ignore[reportAttributeAccessIssue]
    node.image = image
    return node


def area_light(lamp: bpy.types.Object) -> bpy.types.AreaLight:
    assert isinstance(lamp.data, bpy.types.AreaLight)
    return lamp.data


def camera_data(camera: bpy.types.Object) -> bpy.types.Camera:
    assert isinstance(camera.data, bpy.types.Camera)
    return camera.data


def set_curve_points(curves: bpy.types.Curves, positions: np.ndarray, radii: np.ndarray) -> None:
    position = curves.attributes['position']
    radius = curves.attributes.get('radius') or curves.attributes.new('radius', 'FLOAT', 'POINT')
    assert isinstance(position, bpy.types.FloatVectorAttribute)
    assert isinstance(radius, bpy.types.FloatAttribute)
    position.data.foreach_set('vector', positions.astype(np.float32).ravel())
    radius.data.foreach_set('value', radii.astype(np.float32).ravel())
