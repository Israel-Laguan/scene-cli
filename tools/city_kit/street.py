"""Snap the street kit into a small street in scene-cli, and draw it.

From the `tools` folder, after blockout.py and with a built scene-cli:
    python3 -m city_kit.street ../target/city_kit ../target/city_kit_pictures
With the folder of detail.py as a third argument, it uses the finished pieces, and other wall colours from the folders `rose` and
`ochre` in it, and draws the street by day and at night.
"""
import json
import struct
from math import pi
from pathlib import Path
import sys

from verification import mcp

ROOT = Path(__file__).resolve().parents[2]
UP = .15
LEFT, RIGHT, BACK = -pi/2, pi/2, pi


def street():
    """Every piece as (name, x, y, z, turn). The main street runs along X and the other one along -Z."""
    out = []
    put = lambda name, x, y, z, turn=0: out.append((name, x, y, z, turn))
    for x in (-15, -9, -3):
        put('road-straight', x, 0, 0)
    put('road-crossing', 3, 0, 0)
    put('road-junction', 9, 0, 0)
    for z in (-6, -12):
        put('road-straight', 9, 0, z, RIGHT)
    for i in range(7):
        put('sidewalk', -16.5+3*i, 0, -4.5)
    put('sidewalk-corner', 4.5, 0, -4.5)
    for z in (-7.5, -10.5, -13.5):
        put('sidewalk', 4.5, 0, z, RIGHT)
    for i in range(10):
        put('sidewalk', -16.5+3*i, 0, 4.5, BACK)

    def floor(x, level, piece, paint=''):
        put(piece+paint, x, UP+3*level, -6)
    # A corner building of three floors, 6 m wide on the main street.
    for level in range(3):
        y = UP+3*level
        put('corner-ground' if level == 0 else 'corner-upper', 1.5, y, -7.5)
        floor(-1.5, level, ('shop-open', 'wall-balcony', 'wall-window')[level])
        put(('shop-grille', 'wall-window', 'wall-balcony')[level], 3, y, -10.5, RIGHT)
        for z in (-7.5, -10.5):
            put('wall-side', -3, y, z, LEFT)
    for x in (-1.5, 1.5):
        for z in (-7.5, -10.5):
            put('roof-corner' if (x, z) == (1.5, -7.5) else 'roof', x, UP+9, z)
    put('parapet-corner', 1.5, UP+9, -7.5)
    put('parapet', -1.5, UP+9, -6)
    put('parapet', 3, UP+9, -10.5, RIGHT)
    put('water-tank', -1.5, UP+9, -10)
    put('sign', -2.7, UP+3, -6)
    # Two floors, ready for a third.
    for x, (low, high) in {-4.5: ('street-door', 'wall-window'), -7.5: ('shop-shutter', 'wall-balcony')}.items():
        floor(x, 0, low, '@rose')
        floor(x, 1, high, '@rose')
        for z in (-7.5, -10.5):
            put('roof', x, UP+6, z)
    for x in (-3.2, -6, -8.8):
        for z in (-6.2, -9, -11.8):
            put('rebar-column', x, UP+6, z)
    for z in (-7.5, -10.5):
        put('wall-side', -9, UP+3, z, LEFT)
    # One floor.
    for x, low in {-10.5: 'shop-open', -13.5: 'shop-grille', -16.5: 'shop-shutter'}.items():
        floor(x, 0, low, '@ochre')
        put('parapet@ochre', x, UP+3, -6)
        for z in (-7.5, -10.5):
            put('roof', x, UP+3, z)
    put('water-tank', -13.5, UP+3, -10)
    for z in (-7.5, -10.5):
        put('wall-side', -18, UP, z, LEFT)
    # Floors inside the buildings. The sidewalk goes on under the round corner.
    for x in (-16.5, -13.5, -10.5, -7.5, -4.5, -1.5, 1.5):
        for z in (-7.5, -10.5):
            put('roof', x, UP, z)
    # The back of every building, so nobody looks through a shop.
    for x, floors in {-16.5: 1, -13.5: 1, -10.5: 1, -7.5: 2, -4.5: 2, -1.5: 3, 1.5: 3}.items():
        for level in range(floors):
            put('wall-side', x, UP+3*level, -12, BACK)
    # The square and the market on the other side.
    for x in (-4.5, -1.5, 1.5, 4.5, 7.5, 10.5):
        for z in (7.5, 10.5, 13.5):
            if x in (4.5, 7.5) and z < 13:
                put('plaza-energy', x, 0, z)
            else:
                put('roof', x, UP, z)
    for z in (7.5, 10.5, 13.5):
        put('market-roof', -12, UP, z)
        for x in (-16.5, -13.5, -10.5, -7.5):
            put('roof', x, UP, z)
        put('market-counter', -13.5, UP, z, RIGHT)
        put('market-counter', -10.5, UP, z, LEFT)
    for x, z in ((-4.5, 8), (-1.5, 8), (1.5, 8)):
        put('market-stall', x, UP, z, BACK)
    return out


LIGHT = {
    'day': [('sun', 'directional', [14, 24, 16], [0, 0, 0], 2.4, '#fff1dc', True), ('sky', 'directional', [-12, 14, 10], [0, 0, 0], .7, '#dce8ff', False),
            ('back', 'directional', [4, 10, -20], [0, 0, 0], .6, '#ffffff', False)],
    'night': [('moon', 'directional', [-10, 20, 14], [0, 0, 0], .06, '#8fa6d8', False)]
             + [(f'lamp{i}', 'point', [x, y, z], [x, 0, z], power, colour, False) for i, (x, y, z, power, colour) in enumerate((
                 (-1.5, 2.3, -7.6, 1.6, '#eef4ff'), (-10.5, 2.3, -7.6, 1.6, '#eef4ff'), (6.0, 6.5, -2.4, 9, '#ffb45e'), (-9, 6.5, -2.4, 9, '#ffb45e'),
                 (-3.3, 4.7, -4.4, .5, '#ffc98a'), (-4.5, 2.1, 7.8, .9, '#ffe9c4'), (1.5, 2.1, 7.8, .9, '#ffe9c4'), (-12, 4.2, 9, 2.5, '#eef4ff')))],
}


def night_sky(path):
    """scene-cli always draws a grey sky, so the night has a dark box around it."""
    r = 80
    points = b''.join(struct.pack('<3f', x, y, z) for x in (-r, r) for y in (-r, r) for z in (-r, r))
    sides = [0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4, 1, 5, 7, 1, 7, 3]
    data = points+struct.pack(f'<{len(sides)}H', *sides)
    doc = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name='sky')], buffers=[dict(byteLength=len(data))],
               extensionsUsed=['KHR_materials_unlit'],
               materials=[dict(doubleSided=True, extensions=dict(KHR_materials_unlit={}), pbrMetallicRoughness=dict(baseColorFactor=[.006, .009, .022, 1]))],
               meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])],
               bufferViews=[dict(buffer=0, byteLength=96), dict(buffer=0, byteOffset=96, byteLength=72)],
               accessors=[dict(bufferView=0, componentType=5126, count=8, type='VEC3', min=[-r]*3, max=[r]*3), dict(bufferView=1, componentType=5123, count=36, type='SCALAR')])
    text = json.dumps(doc).encode()
    text += b' '*(-len(text) % 4)
    path.write_bytes(b'glTF'+struct.pack('<II', 2, 28+len(text)+len(data))+struct.pack('<I', len(text))+b'JSON'+text+struct.pack('<I', len(data))+b'BIN\0'+data)


def main(kit, out, finished=None):
    kit, out = kit.resolve(), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out/'library.json').write_text('[]')
    lights = lambda time: {n: dict(id=n, kind=kind, pos=pos, target=target, intensity=power, colorHex=colour, castShadow=shadow) for n, kind, pos, target, power, colour, shadow in LIGHT[time]}
    empty = lambda time='day': dict(schemaVersion=2, id=f'street_{time}', name='Las Flores street', fps=24, renderWidth=1600, renderHeight=900, renderPass='pbr',
                                    placements={}, lights=lights(time))
    args = ('--library', str(out/'library.json'), '--blob-dir', str(out/'blobs'), '--out-dir', str(out), '--software')
    with mcp.Client(str(ROOT/'target/release/scene-cli'), out, *args) as call:
        pieces = json.loads((kit/'pieces.json').read_text())
        files = {p['name']: f"{p['number']:02}-{p['name']}.glb" for p in pieces}
        placed = street()
        missing = set(files)-{name.split('@')[0] for name, *_ in placed}
        print(len(placed), 'placements,', 'not used:' if missing else 'every piece used', *sorted(missing))
        call('load_scene', scene=empty())
        for name in sorted(set(files) | {name for name, *_ in placed}):
            piece, _, colours = name.partition('@')
            better = finished and finished.resolve()/colours/files[piece]
            call('import_asset', path=str(better if better and better.exists() else kit/files[piece]), id=name, kind='Environment')

        night_sky(out/'night-sky.glb')
        call('import_asset', path=str(out/'night-sky.glb'), id='night-sky', kind='Environment')

        def draw(name, pos, target, fov):
            (out/name).unlink(missing_ok=True)
            call('set_camera', pos=pos, target=target, vertical_fov_deg=fov)
            call('capture_photo', out_path=name, width=1600, height=900)
        for time in ('day', 'night') if finished else ('day',):
            call('load_scene', scene=empty(time))
            for n, (name, x, y, z, turn) in enumerate(placed):
                call('add_placement', id=f'p{n}', asset_id=name, transform=dict(pos=[x, y, z], rot=[0, turn, 0]))
            if time == 'night':
                call('add_placement', id='sky', asset_id='night-sky')
            draw(f'street-{time}.png', [16, 10, 18], [-2.5, 2.2, -4], 45)
            draw(f'eye-level-{time}.png', [7.5, 1.75, 3.6], [-3, 3.2, -6.5], 62)
            draw(f'market-{time}.png', [5.5, 2.4, 3.5], [-7, 1.7, 9.5], 55)
            draw(f'shops-{time}.png', [-4.5, 1.7, 1.5], [-7.5, 2.3, -6.5], 62)
            (out/f'street-{time}.json').unlink(missing_ok=True)
            call('save_scene', path=str(out/f'street-{time}.json'))

        call('load_scene', scene=dict(empty(), id='sheet', lights={
            'sun': dict(id='sun', kind='directional', pos=[-6, 10, 14], target=[0, 0, 0], intensity=2.2, colorHex='#fff1dc', castShadow=False),
            'sky': dict(id='sky', kind='directional', pos=[10, 6, 10], target=[0, 0, 0], intensity=.8, colorHex='#dce8ff', castShadow=False)}))
        for p in pieces:
            i = p['number']-1
            scale = 2.3/max(p['size'])
            row, column = divmod(i, 7)
            call('add_placement', id=p['name'], asset_id=p['name'],
                 transform=dict(pos=[column*3-9, (3-row)*3-(0 if p['size'][2] > .5 else -.8), 0], rot=[.35 if p['size'][2] < .5 else 0, -.55, 0], scale=[scale]*3))
        draw('pieces.png', [0, 6.6, 30], [0, 5.5, 0], 24)


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:4]))
