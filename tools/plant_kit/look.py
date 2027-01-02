"""Draw the plants with Blender: first how they stand along the valley road, then each one close up, then the three versions.

Needs bpy. From the repository root: python tools/plant_kit/look.py target/plant_kit target/plant_kit_pictures [valley NAME... lods]
"""
from math import cos, pi, radians, sin
from pathlib import Path
import sys

import bpy
from mathutils import Vector
import numpy as np

KIT, OUT = (Path(p).resolve() for p in sys.argv[1:3])
NAMES = ['molle-tree', 'canary-palm', 'olive-tree', 'carrizo-cane', 'maize-row', 'candelabro-cactus']


def start(samples=48):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = samples, True, 4
    scene.cycles.transparent_max_bounces = 60
    scene.render.threads_mode, scene.render.threads = 'FIXED', 2
    scene.view_settings.view_transform = 'AgX'
    world = scene.world = bpy.data.worlds.new('sky')
    world.use_nodes = True
    # Blue above and pale with haze at the horizon.
    nodes, links = world.node_tree.nodes, world.node_tree.links
    where, split, ramp = (nodes.new(k) for k in ('ShaderNodeTexCoord', 'ShaderNodeSeparateXYZ', 'ShaderNodeValToRGB'))
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (.80, .80, .76, 1), (.13, .30, .68, 1)
    ramp.color_ramp.elements[1].position = .55
    links.new(where.outputs['Generated'], split.inputs[0])
    links.new(split.outputs['Z'], ramp.inputs[0])
    links.new(ramp.outputs[0], nodes['Background'].inputs[0])
    world.node_tree.nodes['Background'].inputs[1].default_value = .85
    sun = bpy.data.objects.new('sun', bpy.data.lights.new('sun', 'SUN'))
    sun.data.energy, sun.data.angle, sun.data.color = 4.2, .01, (1, .93, .82)
    sun.rotation_euler = (radians(48), 0, radians(-38))
    scene.collection.objects.link(sun)
    return scene


def load(name):
    """Import a file and give back its mesh, as another program reads it."""
    old = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(KIT/f'{name}.glb'))
    ob = next(o for o in bpy.data.objects if o not in old and o.type == 'MESH')
    for slot in ob.material_slots:
        tree = slot.material.node_tree
        shader = next(n for n in tree.nodes if n.type == 'BSDF_PRINCIPLED')
        if not any(n.type in ('VERTEX_COLOR', 'ATTRIBUTE') for n in tree.nodes):
            attribute, mix = tree.nodes.new('ShaderNodeVertexColor'), tree.nodes.new('ShaderNodeMixRGB')
            attribute.layer_name = ob.data.color_attributes[0].name
            mix.blend_type, mix.inputs[0].default_value = 'MULTIPLY', 1
            link = shader.inputs['Base Color'].links[0]
            tree.links.new(link.from_socket, mix.inputs[1])
            tree.links.new(attribute.outputs[0], mix.inputs[2])
            tree.links.new(mix.outputs[0], shader.inputs['Base Color'])
    bpy.context.scene.collection.objects.unlink(ob) if ob.name in bpy.context.scene.collection.objects else None
    return ob


def put(ob, x, y, z=0, turn=0., size=1., lean=0.):
    copy = bpy.data.objects.new(ob.name, ob.data)
    copy.matrix_world = ob.matrix_world
    copy.rotation_mode = 'XYZ'
    copy.location, copy.rotation_euler, copy.scale = (x, y, z), (ob.matrix_world.to_euler().x+lean, 0, turn), (size,)*3
    bpy.context.scene.collection.objects.link(copy)


def flat(name, colour, rough=.95, spots=0.):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    shader = m.node_tree.nodes['Principled BSDF']
    shader.inputs['Roughness'].default_value = rough
    shader.inputs['Base Color'].default_value = (*colour, 1)
    if spots:
        n, mix, where = (m.node_tree.nodes.new(k) for k in ('ShaderNodeTexNoise', 'ShaderNodeMixRGB', 'ShaderNodeNewGeometry'))
        n.inputs['Scale'].default_value, n.inputs['Detail'].default_value = spots, 8
        mix.inputs[1].default_value, mix.inputs[2].default_value = (*(c*.62 for c in colour), 1), (*(min(1, c*1.35) for c in colour), 1)
        m.node_tree.links.new(where.outputs['Position'], n.inputs['Vector'])
        m.node_tree.links.new(n.outputs[0], mix.inputs[0])
        m.node_tree.links.new(mix.outputs[0], shader.inputs['Base Color'])
    return m


def sheet(name, xs, ys, height, material):
    points = [(x, y, height(x, y)) for y in ys for x in xs]
    w = len(xs)
    faces = [(j*w+i, j*w+i+1, j*w+w+i+1, j*w+w+i) for j in range(len(ys)-1) for i in range(w-1)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    mesh.polygons.foreach_set('use_smooth', [True]*len(faces))
    mesh.materials.append(material)
    bpy.context.scene.collection.objects.link(bpy.data.objects.new(name, mesh))


FAR = 5000  # metres that the camera sees


def shoot(pos, target, name, size, fov):
    scene = bpy.context.scene
    camera = bpy.data.objects.new('camera', bpy.data.cameras.new('camera'))
    camera.location = pos
    camera.rotation_euler = (Vector(target)-Vector(pos)).to_track_quat('-Z', 'Y').to_euler()
    camera.data.angle, camera.data.clip_end = radians(fov), FAR
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.filepath = str(OUT/f'{name}.png')
    bpy.ops.render.render(write_still=True)


def person(x, y):
    """A plain grey figure of 1.70 m, to show the size."""
    for z, r, h in ((.78, .17, .78), (1.56, .12, .14)):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=1, location=(x, y, z))
        ob = bpy.context.object
        ob.scale = (r, r, h)
        ob.data.materials.append(flat('figure', (.35, .36, .4)))
        bpy.ops.object.shade_smooth()


def alone(name):
    start(12)
    ob = load(name)
    put(ob, 0, 0, turn=.4)
    high = max((ob.matrix_world @ Vector(c)).z for c in ob.bound_box)
    wide = max(max(abs((ob.matrix_world @ Vector(c)).x) for c in ob.bound_box), 1)
    far = max(high, wide*1.7)
    sheet('sand', [-60, 60], [-60, 60], lambda x, y: 0, flat('sand', (.5, .40, .28), spots=2))
    person(wide+.5, -.3)
    shoot((.15*far, -2.1*far, max(1.5, high*.45)), (.25*wide, 0, high*.48), name, (560, 560), 36)


def lods():
    start(20)
    sheet('sand', [-90, 90], [-60, 90], lambda x, y: 0, flat('sand', (.5, .40, .28), spots=2))
    for i, name in enumerate(NAMES):
        for level in range(3):
            ob = load(name+(f'-lod{level}' if level else ''))
            high = max((ob.matrix_world @ Vector(c)).z for c in ob.bound_box)
            put(ob, (i % 3)*13.5+level*4.1, (i//3)*-1.5, 0 if i < 3 else -5.2, size=3.6/max(high, 3.4))
    bpy.data.objects['sand'].hide_render = True
    shoot((17.6, -60, 0), (17.6, 0, -.9), 'lods', (1800, 700), 40)


def valley():
    """The road through the fields: cane along the canal, maize and olives behind it, and bare hills."""
    start(24)
    rng = np.random.default_rng(3)
    kit = {n: load(n) for n in NAMES}
    far = {n: load(n+'-lod1') for n in NAMES}
    hill = lambda x, y: -.03+max(0, y-118)**.9*.52*(1+.16*sin(x*.05)+.10*sin(x*.13+y*.05)+.07*sin(x*.31-y*.03))
    sheet('sand', np.linspace(-500, 600, 260), np.linspace(-40, 560, 170), hill, flat('sand', (.55, .43, .30), spots=.6))
    sheet('end', np.linspace(700, 1900, 60), np.linspace(-1500, 900, 90), lambda x, y: -1+max(0, x-760)**.8*1.1*(1+.3*sin(y*.006)+.12*sin(y*.021+x*.01)), flat('far', (.52, .44, .36)))
    sheet('soil', [-300, 300], [9, 104], lambda x, y: .0, flat('soil', (.20, .125, .075), spots=3))
    sheet('road', [-300, 300], [-3.6, 3.6], lambda x, y: .03, flat('road', (.10, .095, .09), spots=5))
    for y in (-3.3, 3.3):
        sheet('line', [-300, 300], [y-.06, y+.06], lambda x, y: .04, flat('white', (.7, .7, .65)))
    for x in np.arange(-300, 300, 9):
        sheet('dash', [x, x+3], [-.06, .06], lambda x, y: .04, flat('yellow', (.65, .42, .05)))
    sheet('canal', [-300, 300], [9.2, 10.4], lambda x, y: .02, flat('concrete', (.45, .42, .36), spots=3))
    sheet('water', [-300, 300], [9.45, 10.15], lambda x, y: .035, flat('water', (.17, .14, .08), .08))
    for i, x in enumerate(np.arange(-20, 150, 9)):
        put(kit['canary-palm'], x, -7.2+rng.normal(0, .15), turn=rng.uniform(0, 6), size=rng.uniform(.8, 1.05))
    for x in np.arange(-6, 190, 1.9):
        if not 18 < x < 47:
            put((kit if x < 40 else far)['carrizo-cane'], x, 11.9+rng.normal(0, .25), turn=rng.uniform(0, 6), size=rng.uniform(.75, 1.1))
    for x, y, s in ((19.5, 12.6, 1.0), (62, 7.2, .9), (110, 7.4, 1.1)):
        put(kit['molle-tree'], x, y, turn=x, size=s)
    for y in np.arange(14, 44, .8):
        for x in np.arange(23, 92, 3):
            put((kit if y < 20 and x < 50 else far)['maize-row'], x, y, turn=pi*rng.integers(2), size=rng.uniform(.9, 1.05))
    for y in np.arange(50, 103, 7.5):
        for x in np.arange(-10, 210, 7.5):
            put(far['olive-tree'], x, y, turn=rng.uniform(0, 6), size=rng.uniform(.8, 1.1))
    for x, y in ((66, 128), (92, 134), (120, 130), (150, 136), (185, 128), (230, 132)):
        put(kit['candelabro-cactus'], x, y, hill(x, y)-.1, turn=x, size=rng.uniform(.9, 1.15))
    shoot((-9, -1.4, 2.6), (40, 5.5, 8.2), 'valley', (1600, 900), 68)


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for what in sys.argv[3:] or ['valley', *NAMES, 'lods']:
        dict(valley=valley, lods=lods).get(what, lambda: alone(what))()
