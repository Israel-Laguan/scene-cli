"""Draw the square on the map with Blender. Needs bpy and the output of place.py. From the repository root:
    python tools/plaza/picture.py target/plaza_stage target/plaza_pictures [VIEW...]
"""
from math import pi
from pathlib import Path
import json
import sys

import bpy
from mathutils import Matrix, Vector
import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
ROOT = TOOLS.parent
sys.path.insert(0, str(TOOLS/'plant_kit'))
import look  # noqa: E402
from look import flat, start  # noqa: E402

STAGE, OUT = Path(sys.argv[1]), Path(sys.argv[2])


def turn_up(p):
    """Stage points, y up, as Blender points, z up."""
    p = np.asarray(p)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def mesh(name, grid, material, colour=None):
    g = turn_up(grid)
    rows, cols = g.shape[:2]
    i = np.arange(rows*cols).reshape(rows, cols)
    faces = np.stack([i[1:, :-1], i[1:, 1:], i[:-1, 1:], i[:-1, :-1]], -1).reshape(-1, 4)
    m = bpy.data.meshes.new(name)
    m.from_pydata(g.reshape(-1, 3).tolist(), [], faces.tolist())
    if colour is not None:
        a = m.color_attributes.new('ground', 'FLOAT_COLOR', 'POINT')
        a.data.foreach_set('color', np.c_[colour.reshape(-1, 3), np.ones(rows*cols)].astype(np.float32).ravel())
    for p in m.polygons:
        p.use_smooth = True
    ob = bpy.data.objects.new(name, m)
    m.materials.append(material)
    bpy.context.scene.collection.objects.link(ob)
    if sum(p.normal.z for p in list(m.polygons)[:50]) < 0:
        m.flip_normals()
    return ob


def dusty(name, colour=None, rough=.95, haze=(.66, .67, .66), spots=.35):
    """Ground that goes pale with the distance. Without a colour it takes the one of its points."""
    m = flat(name, colour or (1, 1, 1), rough, spots=spots)
    t = m.node_tree
    n, l = t.nodes, t.links
    shader = next(q for q in n if q.type == 'BSDF_PRINCIPLED')
    out = next(q for q in n if q.type == 'OUTPUT_MATERIAL')
    if colour is None:
        attr, grain, mix = n.new('ShaderNodeVertexColor'), n.new('ShaderNodeTexNoise'), n.new('ShaderNodeMix')
        attr.layer_name = 'ground'
        pos = n.new('ShaderNodeNewGeometry')
        l.new(pos.outputs['Position'], grain.inputs['Vector'])
        grain.inputs['Scale'].default_value, grain.inputs['Detail'].default_value = .35, 8
        ramp = n.new('ShaderNodeMapRange')
        ramp.inputs['To Min'].default_value, ramp.inputs['To Max'].default_value = .34, .8
        l.new(grain.outputs['Fac'], ramp.inputs['Value'])
        mix.data_type, mix.blend_type = 'RGBA', 'MULTIPLY'
        mix.inputs['Factor'].default_value = 1
        a, b = [q for q in mix.inputs if q.type == 'RGBA']
        l.new(attr.outputs['Color'], a)
        l.new(ramp.outputs['Result'], b)
        l.new(next(q for q in mix.outputs if q.type == 'RGBA'), shader.inputs['Base Color'])
    far, span, air, both = n.new('ShaderNodeCameraData'), n.new('ShaderNodeMapRange'), n.new('ShaderNodeEmission'), n.new('ShaderNodeMixShader')
    span.inputs['From Min'].default_value, span.inputs['From Max'].default_value = 500, 26000
    span.inputs['To Max'].default_value = 1
    power = n.new('ShaderNodeMath')
    power.operation = 'POWER'
    power.inputs[1].default_value = .55
    scale = n.new('ShaderNodeMath')
    scale.operation = 'MULTIPLY'
    scale.inputs[1].default_value = .8
    air.inputs['Color'].default_value, air.inputs['Strength'].default_value = (*haze, 1), .8
    l.new(far.outputs['View Distance'], span.inputs['Value'])
    l.new(span.outputs['Result'], power.inputs[0])
    l.new(power.outputs[0], scale.inputs[0])
    l.new(scale.outputs[0], both.inputs[0])
    l.new(shader.outputs[0], both.inputs[1])
    l.new(air.outputs[0], both.inputs[2])
    l.new(both.outputs[0], out.inputs['Surface'])
    return m


def load(file):
    path = ROOT/file
    if 'city_kit_final' in file:
        old = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(path))
        ob = next(o for o in bpy.data.objects if o not in old and o.type == 'MESH')
        bpy.context.scene.collection.objects.unlink(ob)
        return ob
    look.KIT = path.parent
    return look.load(path.stem)


def build(keep=None):
    """Everything of the stage. `keep` takes the x and z of a piece and says whether it can be seen."""
    data, info = np.load(STAGE/'place.npz'), json.loads((STAGE/'place.json').read_text())
    at, index = data['at'], data['index']
    shelf, link = {}, bpy.context.scene.collection.objects.link
    for i, (x, y, z, turn, a, b, c) in zip(index.tolist(), at.tolist()):
        if keep and not keep(x, z):
            continue
        if i not in shelf:
            shelf[i] = load(info['files'][i])
            for im in bpy.data.images:  # A town does not need more, and the memory is short.
                if max(im.size) > 1024:
                    im.scale(1024, 1024)
        ob = bpy.data.objects.new('p', shelf[i].data)
        ob.matrix_world = Matrix.Translation((x, -z, y))@Matrix.Rotation(turn, 4, 'Z')@Matrix.Diagonal((a, c, b, 1))@shelf[i].matrix_world
        link(ob)
    mesh('land', data['ground'], dusty('land'), data['colour'])
    mesh('water', data['water'], flat('river', (.085, .13, .105), .08, spots=0))
    road = dusty('road', (.24, .235, .23), .9)
    for k in data.files:
        if k.startswith('road_') and len(data[k]) > 1:
            mesh(k, data[k], road)
    for m in bpy.data.materials:
        m.cycles.emission_sampling = 'NONE'
    print(len(shelf), 'files in the scene')


def person(x, z, y=0.):
    look.person(x, -z)
    for ob in bpy.context.scene.collection.objects[-2:]:
        ob.location.z += y


def shoot(eye, target, name, fov, size=(1600, 900), flat_=None):
    look.OUT = OUT
    if flat_:
        scene = bpy.context.scene
        camera = bpy.data.objects.new('camera', bpy.data.cameras.new('camera'))
        camera.data.type, camera.data.ortho_scale, camera.data.clip_end = 'ORTHO', flat_, 5000
        camera.location = (eye[0], -eye[2], eye[1])
        scene.collection.objects.link(camera)
        scene.camera = camera
        scene.render.resolution_x, scene.render.resolution_y = size
        scene.render.filepath = str(OUT/f'{name}.png')
        bpy.ops.render.render(write_still=True)
        return
    look.FAR = 60000
    look.shoot((eye[0], -eye[2], eye[1]), (target[0], -target[2], target[1]), name, size, fov)


def light(samples, height=.9, side=.6, colour=(1, .9, .76), power=4.2):
    scene = start(samples)
    scene.render.threads = 4
    sun = bpy.data.objects['sun']
    sun.rotation_euler, sun.data.color, sun.data.energy = (height, 0, side), colour, power
    return scene


def air():
    """From the south: the terminal on the left, the square in the middle, the river on the right, the Andes at the end."""
    light(40, .95, .75)
    build()
    shoot((170, 92, 352), (241, 14, 40), 'air', 60)


def arrival():
    """From the footbridge of the last stop, along Calle Tercera to the square."""
    light(40, .9, -.7)
    build(lambda x, z: x > 88 and abs(z-75) < 15+.8*(x-88))
    for x, z in ((141, 78.9), (152, 71.2), (168, 74), (190, 79), (205, 71), (214, 75), (229, 77)):
        person(x, z)
    shoot((119, 9.6, 79.5), (256, 4.5, 73), 'arrival', 50)


def on_foot():
    """At the end of Calle Tercera, with the bandstand before one."""
    light(40, .9, -.6)
    build(lambda x, z: x > 190 and abs(z-75) < 22+1.1*(x-190))
    for x, z in ((214, 76.5), (219, 73.3), (232, 78), (236, 70), (243, 77.5), (224.5, 79)):
        person(x, z)
    shoot((207.5, 1.75, 76.3), (256, 5.6, 72.5), 'on-foot', 62)


def river():
    """From the far bank: the Puente Viejo, the houses over the water, the towers of the church and of the town hall."""
    light(40, 1.0, .95, (1, .84, .62))
    eye = (391, 212)
    build(lambda x, z: z < 330 and (x-eye[0])**2+(z-eye[1])**2 > 15**2)
    shoot((eye[0], 1.4, eye[1]), (327, 6.5, 100), 'river', 62)


def plan():
    """Straight down, north up: the station on the left and the river on the right."""
    light(32, .8, .6)
    build()
    shoot((226, 900, 92), None, 'plan', 0, (1600, 1000), 480)


VIEWS = dict(air=air, arrival=arrival, **{'on-foot': on_foot}, river=river, plan=plan)

if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[3:] or VIEWS:
        VIEWS[name]()
