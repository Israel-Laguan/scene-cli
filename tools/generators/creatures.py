"""Make the small creatures that the rig checks use. Every part of them is made here, so they can be shared freely (CC0-1.0).

Run from the `tools` folder: python3 -m generators.creatures [--check]
"""
import argparse
import json
from pathlib import Path
import struct

import numpy as np

OUT = Path(__file__).resolve().parents[2]/'tests/assets/models/creatures'
# Name, parent, place in metres and how thick the part is. Y is up and the front is +Z. The names are those of Mixamo.
BODY = [
    ('Hips', None, (0, .95, 0), .15), ('Spine', 'Hips', (0, 1.08, 0), .14), ('Spine1', 'Spine', (0, 1.24, 0), .16), ('Neck', 'Spine1', (0, 1.46, 0), .06),
    ('Head', 'Neck', (0, 1.55, 0), .1),
    ('LeftArm', 'Spine1', (.18, 1.4, 0), .05), ('LeftForeArm', 'LeftArm', (.45, 1.4, 0), .04), ('LeftHand', 'LeftForeArm', (.7, 1.4, 0), .04),
    ('RightArm', 'Spine1', (-.18, 1.4, 0), .05), ('RightForeArm', 'RightArm', (-.45, 1.4, 0), .04), ('RightHand', 'RightForeArm', (-.7, 1.4, 0), .04),
    ('LeftUpLeg', 'Hips', (.1, .9, 0), .07), ('LeftLeg', 'LeftUpLeg', (.1, .5, 0), .06), ('LeftFoot', 'LeftLeg', (.1, .08, 0), .05),
    ('RightUpLeg', 'Hips', (-.1, .9, 0), .07), ('RightLeg', 'RightUpLeg', (-.1, .5, 0), .06), ('RightFoot', 'RightLeg', (-.1, .08, 0), .05),
]
TIPS = dict(Head=(0, 1.75, 0), LeftHand=(.85, 1.4, 0), RightHand=(-.85, 1.4, 0), LeftFoot=(.1, .02, .16), RightFoot=(-.1, .02, .16))
WINGS = [(f'Wing_{s}_{i+1}', f'Wing_{s}_{i}' if i else 'Spine1', (x*w, 1.4+.05*i, -.14-.08*i), .03) for s, w in (('L', 1), ('R', -1)) for i, x in enumerate((.08, .45, .85))]
WING_TIPS = dict(Wing_L_3=(1.2, 1.42, -.4), Wing_R_3=(-1.2, 1.42, -.4))
TAIL = [(f'Tail{i+1}', f'Tail{i}' if i else 'Hips', (0, .92-.12*i, -.14-.18*i), .045-.008*i) for i in range(4)]
TAIL_TIP = dict(Tail4=(0, .46, -.86))
DIGITS = [(f'{side}Hand{digit}{k+1}', f'{side}Hand{digit}{k}' if k else f'{side}Hand', (sign*(.76+.03*k), 1.4, z), .008)
          for side, sign in (('Left', 1), ('Right', -1)) for digit, z in (('Thumb', .05), ('Index', .03), ('Middle', .01), ('Ring', -.01), ('Pinky', -.03)) for k in range(3)]


def massive(joints):
    """Broad shoulders and long arms on short legs."""
    out = []
    for name, parent, (x, y, z), thick in joints:
        if 'Arm' in name or 'Hand' in name:
            x = np.sign(x)*(abs(x)*1.15+.14)
        out.append((name, parent, (float(x), y, z), thick*1.6))
    return out


def turn(axis, degrees):
    half = np.radians(degrees)/2
    return [*(np.array(axis, float)*np.sin(half)), np.cos(half)]


def creature(path, joints, tips, *, bare=(), loose=(), swing=(), title=''):
    """`bare` joints move no skin, and `loose` ones hang at the top of the scene instead of on their parent."""
    names = [j[0] for j in joints]
    at = {j[0]: np.array(j[2], float) for j in joints}
    children = {n: [j[0] for j in joints if j[1] == n] for n in names}
    points, normals, owners, weights, triangles = [], [], [], [], []
    for name, parent, _, thick in joints:
        if name in bare:
            continue
        # From the joint to its tip, or to the child that goes on the farthest.
        end = tips.get(name)
        if end is None:
            end = max((at[c] for c in children[name]), key=lambda p: np.linalg.norm(p-at[name]), default=at[name]+[0, .05, 0])
        start, end = at[name], np.array(end, float)
        way = (end-start)/np.linalg.norm(end-start)
        side = np.cross(way, [0, 0, 1] if abs(way[2]) < .9 else [1, 0, 0])
        side /= np.linalg.norm(side)
        up = np.cross(side, way)
        first = len(points)
        for place, share in ((start, .5), (start+(end-start)*.35, 1.), (end, 1.)):
            for a, b in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
                out = (side*a+up*b)
                points.append(place+out*thick)
                normals.append(out/np.linalg.norm(out))
                # The surface goes on from the part before, as in a real skin.
                own = share if parent and parent not in bare and name not in loose else 1.
                owners.append([names.index(name), names.index(parent) if own < 1 else 0, 0, 0])
                weights.append([own, 1-own, 0, 0])
        for ring in (0, 4):
            for k in range(4):
                a, b, c, d = first+ring+k, first+ring+(k+1) % 4, first+ring+4+(k+1) % 4, first+ring+4+k
                triangles += [a, b, c, a, c, d]
        triangles += [first+2, first+1, first, first+3, first+2, first, first+8, first+9, first+10, first+8, first+10, first+11]
    # The front of each triangle is on the side of its normals.
    corners = np.array(points)
    flat = np.array(triangles).reshape(-1, 3)
    # Caps have no normals of their own, so they look away from the middle of their part.
    middle = np.array([corners[k//12*12:k//12*12+12].mean(0) for k in flat[:, 0]])
    faces = np.cross(corners[flat[:, 1]]-corners[flat[:, 0]], corners[flat[:, 2]]-corners[flat[:, 0]])
    inward = np.einsum('ij,ij->i', faces, corners[flat].mean(1)-middle) < 0
    flat[inward] = flat[inward][:, [0, 2, 1]]
    triangles = flat.ravel().tolist()
    blob, views, accessors = bytearray(), [], []

    def add(values, kind, component, dtype, **more):
        values = np.asarray(values, dtype)
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=values.nbytes))
        blob.extend(values.tobytes())
        blob.extend(bytes(-len(blob) % 4))
        accessors.append(dict(bufferView=len(views)-1, componentType=component, count=len(values) if kind == 'SCALAR' or values.ndim > 1 else 1, type=kind, **more))
        return len(accessors)-1
    points = np.round(np.array(points), 6)
    attributes = dict(POSITION=add(points, 'VEC3', 5126, '<f4', min=points.min(0).round(6).tolist(), max=points.max(0).round(6).tolist()),
                      NORMAL=add(np.round(normals, 6), 'VEC3', 5126, '<f4'), JOINTS_0=add(owners, 'VEC4', 5123, '<u2'), WEIGHTS_0=add(weights, 'VEC4', 5126, '<f4'))
    index = add(triangles, 'SCALAR', 5123, '<u2')
    binds = np.tile(np.eye(4), (len(names), 1, 1))
    for k, name in enumerate(names):
        binds[k, 3, :3] = -at[name]
    bind = add(binds.reshape(-1, 16), 'MAT4', 5126, '<f4')
    nodes = []
    for name, parent, *_ in joints:
        base = at[parent] if parent and name not in loose else 0
        node = dict(name=name, translation=np.round(at[name]-base, 6).tolist())
        if below := [names.index(c) for c in children[name] if c not in loose]:
            node['children'] = below
        nodes.append(node)
    nodes.append(dict(name='Creature', mesh=0, skin=0))
    times = add([0, .5, 1, 1.5, 2], 'SCALAR', 5126, '<f4', min=[0], max=[2])
    channels, samplers = [], []
    for name, axis, degrees in swing:
        keys = add([turn(axis, degrees*f) for f in (0, 1, 0, -1, 0)], 'VEC4', 5126, '<f4')
        channels.append(dict(sampler=len(samplers), target=dict(node=names.index(name), path='rotation')))
        samplers.append(dict(input=times, output=keys, interpolation='LINEAR'))
    doc = dict(asset=dict(version='2.0', generator='scene-cli creatures', copyright='CC0-1.0'), scene=0,
               scenes=[dict(name=title, nodes=[i for i, j in enumerate(joints) if j[1] is None or j[0] in loose]+[len(names)])], nodes=nodes,
               meshes=[dict(name='Creature', primitives=[dict(attributes=attributes, indices=index, material=0)])],
               materials=[dict(name='hide', pbrMetallicRoughness=dict(baseColorFactor=[.35, .5, .3, 1], metallicFactor=0, roughnessFactor=.8))],
               skins=[dict(name='rig', joints=list(range(len(names))), inverseBindMatrices=bind, skeleton=0)],
               animations=[dict(name='move', channels=channels, samplers=samplers)], accessors=accessors, bufferViews=views, buffers=[dict(byteLength=len(blob))])
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    path.write_bytes(struct.pack('<III', 0x46546c67, 2, 28+len(text)+len(blob))+struct.pack('<II', len(text), 0x4e4f534a)+text+struct.pack('<II', len(blob), 0x4e4942)+blob)


def build(folder):
    folder.mkdir(parents=True, exist_ok=True)
    legs = [('LeftUpLeg', (1, 0, 0), 25), ('RightUpLeg', (1, 0, 0), -25), ('LeftArm', (0, 0, 1), -50), ('RightArm', (0, 0, 1), 50)]
    flap = [('Wing_L_1', (0, 0, 1), 30), ('Wing_L_2', (0, 0, 1), 20), ('Wing_R_1', (0, 0, 1), -30), ('Wing_R_2', (0, 0, 1), -20)]
    wag = [('Hips', (0, 1, 0), 15), ('Tail1', (0, 1, 0), 20), ('Tail2', (0, 1, 0), 20), ('Tail3', (0, 1, 0), 20)]
    ogre = massive(BODY)
    ogre_tips = TIPS | dict(LeftHand=(1.15, 1.4, 0), RightHand=(-1.15, 1.4, 0))
    creature(folder/'ogre.glb', ogre, ogre_tips, swing=legs, title='An ogre whose hands are one piece')
    creature(folder/'ogre_bare_fingers.glb', ogre+[(n, p, (x+np.sign(x)*.25, y, z), t) for n, p, (x, y, z), t in DIGITS], ogre_tips,
             bare=[d[0] for d in DIGITS], swing=legs, title='The same with finger joints that move nothing')
    creature(folder/'winged.glb', BODY+WINGS, TIPS | WING_TIPS, swing=legs+flap, title='Somebody with wings')
    creature(folder/'winged_loose.glb', BODY+WINGS, TIPS | WING_TIPS, loose=['Wing_L_1'], swing=legs+flap, title='The left wing does not hang on the body')
    creature(folder/'tailed.glb', BODY+TAIL, TIPS | TAIL_TIP, swing=legs+wag, title='Somebody with a tail')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--check', action='store_true', help='compare with the files that are there')
    if not parser.parse_args().check:
        return build(OUT)
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        build(Path(folder))
        new = {p.name: p.read_bytes() for p in Path(folder).iterdir()}
    if new != {p.name: p.read_bytes() for p in OUT.glob('*.glb')}:
        raise SystemExit('the creatures are not as the script makes them')
    print(f'{len(new)} creatures are as the script makes them')


if __name__ == '__main__':
    main()
