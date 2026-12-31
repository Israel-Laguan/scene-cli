"""The ten demo scenes of Il Teatrino, with silent acting. The table is that of its tools/rendering/demos.py at 6309cab, unchanged.

`scene_file` makes the scene that scene-cli plays. See demos.py for the commands.
"""
import json
from math import radians, tan
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
SCENES = ROOT/'tests/migration/scenes'
MANIFEST = ROOT/'tests/migration/demos.json'
SCORES = ROOT/'tests/migration/scores'
FAMILY = dict(Female_Adult_01='female', Male_Adult_01='male', Female_Child_01='female_child', Male_Child_01='male_child')
BATON = dict(path='models/canonical/prop_baton.glb', half=[.015, .015, .18])
PHONE = dict(path='models/rocketbox/acting_phone.glb', half=[.036, .006, .073])
# The joints of the right arm, for a gesture on top of a walk.
ARM = ','.join(['upper_arm.R', 'forearm.R', 'hand.R'])
BLINKS = dict(autoBlink=[[0, 1]], saccade=[[0, 1]])


def mix(*steps):
    """Expression tracks as `face.blend` writes them. Each step is a frame, the expressions with their weights, and the frames to get there."""
    tracks, now = {}, {}
    for frame, wanted, ease in steps:
        for name in {**now, **wanted}:
            before, after = now.get(name, 0), wanted.get(name, 0)
            keys = tracks.setdefault(name, [])
            start = max(frame-ease, keys[-1][0] if keys else 0)
            if start < frame and not (keys and keys[-1][0] == start):
                keys.append([start, before])
            keys.append([frame, after])
        now = dict(wanted)
    return tracks


def talk(start, words, length=.16):
    """Speech shapes one after the other."""
    return [dict(startSec=round(start+i*length, 3), endSec=round(start+(i+1)*length, 3), viseme=v, weight=.9) for i, v in enumerate(words.split())]


def look(*keys):
    return [dict(frame=f, at=at, **more) for f, at, more in keys]


def score(tracks=None, **fields):
    return dict(version=3, faceLimits=True, **fields, tracks={**BLINKS, **(tracks or {})})


def actor(avatar, clip, performance, at=(0, 0, 0), to=None, turn=0., seconds=(0., 4.), pose='', contacts='', in_place=True, seed=0, layer=''):
    return dict(avatar=avatar, clip=clip, performance=performance, at=at, to=to or at, turn=turn, seconds=seconds, pose=pose, contacts=contacts, in_place=in_place, seed=seed, layer=layer)


# A hand takes a prop from above. So the phone lies on its screen, and the screen is up when the palm turns up.
# Turned and tilted so that the wrist can take it.
LYING = dict(position=[-.12, 1.1, .34], rotation=[-30, -30, 180])
LINE = 'PP aa nn E FF O DD I PP U SS aa RR E TH O CH I PP aa'
DEMOS = {
    'wave': dict(
        title='Look, smile and wave', frames=[0, 30, 42, 52, 62, 112], length=121, eye=(.02, 1.6, 1.6), target=(-.17, 1.56, 0), fov=39,
        actors=[actor('Female_Adult_01', 'wave', score(mix((40, dict(broad_smile=1), 18)), look=look((0, [1.5, 1.2, 2], dict(head=.7)), (28, 'camera', dict(head=.7)))), seconds=(.3, 4.3))]),
    'walk': dict(
        title='Walk and talk', frames=[0, 24, 48, 72, 96, 120], length=121, eye=(.3, 1.5, -1.), end_eye=(.3, 1.5, 2.2), target=(-.12, 1.38, -2.75), end_target=(-.12, 1.38, .45), fov=40,
        actors=[actor('Male_Adult_01', 'walk', score(
            mix((30, dict(happy=.45), 15)), visemes=talk(.6, LINE),
            look=look((0, 'none', {}), (24, 'camera', dict(head=.6)), (84, 'none', {}), (108, 'camera', {})),
            gestures=dict(R=[dict(frame=0, pose='relaxed'), dict(frame=30, pose='talk'), dict(frame=60, pose='present', ease=14), dict(frame=100, pose='relaxed', ease=14)], L=[dict(frame=0, pose='relaxed')])),
            at=(0, 0, -2.8), to=(0, 0, .4), seconds=(0., 4.), layer='talk')]),
    'phone-read': dict(
        title='Pick up a phone and read', frames=[0, 26, 40, 58, 78, 116], length=121, eye=(-.75, 1.5, 1.45), target=(-.06, 1.27, .15), fov=38,
        actors=[actor('Female_Adult_01', 'phone_text', score(
            mix((96, dict(concentrating=.6), 20)), look=look((0, 'camera', {}), (14, 'prop', dict(head=.4))),
            grip=dict(PHONE, R=[0, 0, -.02], holds=[dict(hand='R', start=40, approach=22)],
                      carry=[dict(frame=0, by='world', **LYING), dict(frame=42, by='R', settle=24, **LYING)])), seconds=(0., 4.))]),
    'phone-react': dict(
        title='React to a message', frames=[0, 34, 48, 70, 92, 116], length=121, eye=(-.35, 1.45, 1.2), target=(-.04, 1.42, .1), fov=40,
        actors=[actor('Male_Adult_01', 'phone_text', score(
            mix((0, dict(concentrating=.5), 0), (44, dict(surprised=1), 8), (80, dict(broad_smile=1), 14)),
            look=look((0, 'prop', dict(head=.2)), (84, 'camera', dict(head=.9))),
            grip=dict(PHONE, R=[0, 0, -.02], rotation=[0, 0, 180], holds=[dict(hand='R', start=0)], carry=[dict(frame=0, by='R')])), seconds=(4., 8.))]),
    'baton': dict(
        title='A baton in both hands', frames=[0, 24, 48, 72, 96, 120], length=121, eye=(.5, 1.5, 1.6), target=(0, 1.32, .1), fov=38,
        actors=[actor('Male_Adult_01', 'idle_breathe', score(
            mix((60, dict(determined=1), 25)), look=look((0, 'prop', dict(head=.7)), (62, 'camera', dict(head=.6))),
            grip=dict(BATON, L=[0, 0, .24], R=[0, 0, .08], holds=[dict(hand='L', start=0), dict(hand='R', start=0)],
                      carry=[dict(frame=0, by='world', position=[-.16, 1.12, .42], rotation=[0, 90, 30]), dict(frame=20, by='world', position=[-.16, 1.12, .42], rotation=[0, 90, 30]),
                             dict(frame=60, by='world', position=[-.16, 1.33, .42], rotation=[0, 90, 15])])))]),
    'eye-contact': dict(
        title='One looks away and back', frames=[0, 30, 52, 66, 90, 116], length=121, eye=(0, 1.55, 1.75), target=(0, 1.45, 0), fov=40,
        actors=[actor('Female_Adult_01', 'talk', score(
            mix((40, dict(worried=.6), 15), (100, dict(subtle_smile=1), 18)), visemes=talk(.2, LINE), look=look((0, dict(eyes='Actor1'), dict(head=.4))),
            gestures=dict(R=[dict(frame=0, pose='talk'), dict(frame=70, pose='relaxed')], L=[dict(frame=0, pose='relaxed')])), at=(-.36, 0, 0), turn=48., seconds=(3., 7.)),
                actor('Male_Adult_01', 'listen', score(
                    mix((46, dict(embarrassed=.9), 12), (104, dict(happy=.6), 15)),
                    look=look((0, dict(eyes='Actor0'), dict(head=.4)), (46, [1.1, .7, 1.7], dict(head=.7)), (84, dict(eyes='Actor0'), dict(head=.5)))), at=(.36, 0, 0), turn=-48., seconds=(2., 6.), seed=8)]),
    'point': dict(
        title='A child follows a pointing hand', frames=[0, 28, 40, 58, 84, 116], length=121, eye=(-.44, 1.4, 2.3), target=(-.44, 1.22, 0), fov=46, sign=(-1.32, 1.3, .15),
        actors=[actor('Male_Adult_01', 'idle_breathe', score(
            mix((44, dict(happy=.6), 15)), look=look((0, dict(eyes='Actor1'), dict(head=.5)), (32, dict(object='Sign'), dict(head=.7)), (88, dict(eyes='Actor1'), dict(head=.5))),
            gestures=dict(R=[dict(frame=0, pose='open'), dict(frame=38, pose='point', ease=14)])), at=(-.15, 0, 0), pose='upper_arm.R=0,0,-80'),
                actor('Female_Child_01', 'idle_breathe', score(
                    mix((66, dict(surprised=.55, happy=.4), 12)), look=look((0, dict(eyes='Actor0'), dict(head=.7)), (50, dict(object='Sign'), dict(head=.8))),
                    gestures=dict(R=[dict(frame=0, pose='relaxed')], L=[dict(frame=0, pose='relaxed'), dict(frame=70, pose='open')])), at=(.26, 0, .2), seed=5)]),
    'handoff': dict(
        title='From hand to hand and down', frames=[0, 30, 46, 66, 90, 120], length=121, eye=(0, 1.5, 1.7), target=(0, 1.28, .15), fov=38,
        actors=[actor('Female_Adult_01', 'idle_breathe', score(
            mix((110, dict(subtle_smile=1), 12)), look=look((0, 'prop', dict(head=.8)), (112, 'camera', {})),
            grip=dict(BATON, L=[0, 0, .24], R=[0, 0, .08], holds=[dict(hand='R', start=30, end=68, approach=20), dict(hand='L', start=62, end=98, approach=18, release=14)],
                      carry=[dict(frame=0, by='world', position=[-.34, 1.16, .37], rotation=[15, 90, 0]), dict(frame=34, by='world', position=[-.34, 1.16, .37], rotation=[15, 90, 0]),
                             dict(frame=58, by='world', position=[-.16, 1.35, .37], rotation=[15, 90, 0]), dict(frame=70, by='world', position=[-.16, 1.35, .37], rotation=[15, 90, 0]),
                             dict(frame=94, by='world', position=[.02, 1.16, .37], rotation=[15, 90, 0])])))]),
    'talk': dict(
        title='Silent talking in close-up', frames=[8, 22, 40, 58, 80, 108], length=121, eye=(.1, 1.56, 1.05), target=(0, 1.48, 0), fov=32,
        actors=[actor('Female_Adult_01', 'talk', score(
            mix((30, dict(happy=.4), 15), (76, dict(surprised=.4), 10), (104, dict(happy=.7), 15)), visemes=talk(.15, LINE, .18), look=look((0, 'camera', {}), (62, [.8, 1.3, 1.5], dict(head=.6)), (78, 'camera', {})),
            gestures=dict(R=[dict(frame=0, pose='talk'), dict(frame=50, pose='present', ease=12), dict(frame=95, pose='talk', ease=12)], L=[dict(frame=0, pose='talk')])), seconds=(8., 12.))]),
    'news': dict(
        title='Good news turns bad', frames=[0, 26, 46, 66, 90, 120], length=121, eye=(.2, 1.55, 1.5), target=(0, 1.36, .05), fov=38,
        actors=[actor('Male_Adult_01', 'talk', score(
            mix((22, dict(broad_smile=.9), 14), (46, dict(surprised=.8), 8), (72, dict(worried=.9), 14), (104, dict(sad=1), 18)), look=look((0, 'camera', {}), (80, [.15, .4, 1.], dict(head=.8, follow=22))),
            gestures=dict(R=[dict(frame=0, pose='talk'), dict(frame=44, pose='open'), dict(frame=84, pose='fist', ease=24)], L='mirror')), seconds=(9., 13.))]),
}

# Seconds of the clips whose start depends on the seed of an actor, as the pack of rocketbox-threejs v0.1.5 has them.
SECONDS = {('male', 'listen'): 32.53333282470703, ('female_child', 'idle_breathe'): 2.6666667461395264}
LIGHTS = dict(Key=(7000., (-.35, .35, .14, .85)), Fill=(2200., (-.2, -.5, -.12, .83)))
SIZE = 600


def phase(seed):
    """Where in its clip an actor starts, from 0 to 1, so that a crowd does not move in step."""
    x = seed
    for shift, factor in ((16, 0x7feb352d), (15, 0x846ca68b), (16, 1)):
        x ^= x >> shift
        x = x*factor & 0xffffffff
    return (x >> 8)/16777216


def clip_name(actor):
    """The clip in the model that `demos.py models` makes. A layer is baked into a clip of its own."""
    return f"{actor['clip']}+{actor['layer']}" if actor['layer'] else actor['clip']


def lens(degrees):
    return round(24/(2*tan(radians(degrees)/2)), 5)


def light(name):
    lux, q = LIGHTS[name]
    x, y, z, w = np.array(q)/np.linalg.norm(q)
    back = np.array([2*(x*z+w*y), 2*(y*z-w*x), 1-2*(x*x+y*y)])
    return dict(id=name, kind='directional', pos=[round(float(v), 5) for v in back*5+[0, 1, 0]], target=[0, 1, 0], colorHex='#ffffff', intensity=lux/4000, castShadow=False)


def place(at, turn=0.):
    return dict(pos=list(at), rot=[0, round(radians(turn), 6), 0], scale=[1, 1, 1])


def scene_file(name):
    """The scene, and which models, clips and frames it is about."""
    demo = DEMOS[name]
    models, poses, playing, placements, ends = {}, {}, {}, {}, {}
    for i, a in enumerate(demo['actors']):
        who, model, clip = f'Actor{i}', a['avatar'], clip_name(a)
        models.setdefault(model, []).append(clip)
        start = phase(a['seed'])*SECONDS[FAMILY[a['avatar']], a['clip']] if a['seed'] else 0
        playing[who] = dict(clip=clip, seconds=list(a['seconds']), phase=phase(a['seed']))
        pose = clip
        if a['pose']:
            pose = f'{name}-{who}'
            joint, angles = a['pose'].split('=')
            poses.setdefault(model, {})[pose] = dict(id=pose, label=pose, sourceClip=clip, boneOverrides={joint: [float(v) for v in angles.split(',')]})
        acting = dict(data=a['performance'], seed=a['seed'])
        if grip := a['performance'].get('grip'):
            prop = 'PHONE' if 'phone' in grip['path'] else 'BATON'
            models[prop] = []
            placements['Prop'] = dict(id='Prop', name='Prop', assetId=prop, transform=place((0, 0, 0)))
            acting['prop'] = 'Prop'
        placements[who] = dict(id=who, name=who, assetId=model, transform=place(a['at'], a['turn']), poseOrAnim=pose, score=acting)
        ends[who] = [dict(transform=place(at, a['turn']), animTimeSec=round(sec+start, 6)) for at, sec in zip((a['at'], a['to']), a['seconds'])]
    if 'sign' in demo:
        models['BATON'] = []
        placements['Sign'] = dict(id='Sign', name='Sign', assetId='BATON', transform=place(demo['sign']))
    anchors = [dict(camera=dict(id=f'{name}-{end}', name=end, pos=list(eye), target=list(target), focalLengthMm=lens(demo['fov']), sensorHeightMm=24, rollDeg=0),
                    placements={who: ends[who][i] for who in ends})
               for i, (end, eye, target) in enumerate([('start', demo['eye'], demo['target']), ('end', demo.get('end_eye', demo['eye']), demo.get('end_target', demo['target']))])]
    cut = dict(id=name, order=1, name=demo['title'], durationFrames=demo['length'], deterministicSeed=0, start=anchors[0], end=anchors[1])
    scene = dict(schemaVersion=2, id=f'demo-{name}', name=demo['title'], fps=30, renderWidth=SIZE, renderHeight=SIZE, placements=placements,
                 lights={k: light(k) for k in LIGHTS}, cuts=[cut])
    if poses:
        scene['poseOverrides'] = poses
    return scene, dict(title=demo['title'], frames=demo['frames'], models=models, playing=playing)


def files():
    """Every generated file with its text: a scene for each demo, and what it needs and shows."""
    made = {name: scene_file(name) for name in DEMOS}
    out = {SCENES/f'{name}.json': scene for name, (scene, _) in made.items()}
    out[MANIFEST] = {name: about for name, (_, about) in made.items()}
    return {path: json.dumps(value, indent=1)+'\n' for path, value in out.items()}
