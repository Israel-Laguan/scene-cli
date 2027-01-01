"""Snap the street kit into a small street in scene-cli, and draw it.

From the `tools` folder, after blockout.py and with a built scene-cli:
    python3 -m city_kit.street ../target/city_kit ../target/city_kit_pictures
With the folder of detail.py as a third argument, it draws one corner building with the finished pieces instead.
"""
import json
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

    def floor(x, level, piece):
        put(piece, x, UP+3*level, -6)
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
        floor(x, 0, low)
        floor(x, 1, high)
        for z in (-7.5, -10.5):
            put('roof', x, UP+6, z)
    for x in (-3.2, -6, -8.8):
        for z in (-6.2, -9, -11.8):
            put('rebar-column', x, UP+6, z)
    for z in (-7.5, -10.5):
        put('wall-side', -9, UP+3, z, LEFT)
    # One floor.
    for x, low in {-10.5: 'shop-open', -13.5: 'shop-grille', -16.5: 'shop-shutter'}.items():
        floor(x, 0, low)
        put('parapet', x, UP+3, -6)
        for z in (-7.5, -10.5):
            put('roof', x, UP+3, z)
    put('water-tank', -13.5, UP+3, -10)
    for z in (-7.5, -10.5):
        put('wall-side', -18, UP, z, LEFT)
    # Floors inside the buildings. The sidewalk goes on under the round corner.
    for x in (-16.5, -13.5, -10.5, -7.5, -4.5, -1.5, 1.5):
        for z in (-7.5, -10.5):
            put('roof', x, UP, z)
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


def corner_building():
    """Two floors around a corner, mostly of finished pieces."""
    out = []
    put = lambda name, x, y, z, turn=0: out.append((name, x, y, z, turn))
    for x in (-9, -3, 3):
        put('road-straight', x, 0, 0)
    put('road-junction', 9, 0, 0)
    for z in (-6, -12):
        put('road-straight', 9, 0, z, RIGHT)
    for x in (-10.5, -7.5, -4.5, -1.5, 1.5):
        put('sidewalk', x, 0, -4.5)
    put('sidewalk-corner', 4.5, 0, -4.5)
    for z in (-7.5, -10.5, -13.5):
        put('sidewalk', 4.5, 0, z, RIGHT)
    for level, (corner, front) in enumerate((('corner-ground', 'shop-shutter'), ('corner-upper', 'wall-balcony'))):
        y = UP+3*level
        put(corner, 1.5, y, -7.5)
        for x in (-1.5, -4.5, -7.5):
            put(front, x, y, -6)
        for z in (-10.5, -13.5):
            put(front, 3, y, z, RIGHT)
    for x in (1.5, -1.5, -4.5, -7.5):
        for z in (-7.5, -10.5, -13.5):
            for y in (UP, UP+6):
                put('roof-corner' if (x, y, z) == (1.5, UP+6, -7.5) else 'roof', x, y, z)
    for x in (-8.8, -6, -3, 0):
        put('rebar-column', x, UP+6, -6.3)
    for z in (-9, -12):
        put('rebar-column', 2.7, UP+6, z)
    put('water-tank', -4, UP+6, -9.5)
    return out


def main(kit, out, finished=None):
    kit, out = kit.resolve(), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out/'library.json').write_text('[]')
    light = lambda name, pos, strength, colour, shadow=False: {name: dict(id=name, kind='directional', pos=pos, target=[0, 0, 0], colorHex=colour, intensity=strength, castShadow=shadow)}
    empty = dict(schemaVersion=2, id='street', name='Las Flores street', fps=24, renderWidth=1600, renderHeight=900, renderPass='pbr', placements={},
                 lights={**light('sun', [14, 24, 16], 2.4 if finished else 3, '#fff1dc', True), **light('sky', [-12, 14, 10], .6 if finished else 1, '#dce8ff'), **light('back', [4, 10, -20], .6, '#ffffff')})
    args = ('--library', str(out/'library.json'), '--blob-dir', str(out/'blobs'), '--out-dir', str(out), '--software')
    with mcp.Client(str(ROOT/'target/release/scene-cli'), out, *args) as call:
        pieces = json.loads((kit/'pieces.json').read_text())
        call('load_scene', scene=empty)
        for p in pieces:
            file = f"{p['number']:02}-{p['name']}.glb"
            better = finished and finished.resolve()/file
            call('import_asset', path=str(better if better and better.exists() else kit/file), id=p['name'], kind='Environment')
        placed = corner_building() if finished else street()
        for n, (name, x, y, z, turn) in enumerate(placed):
            call('add_placement', id=f'{name}-{n}', asset_id=name, transform=dict(pos=[x, y, z], rot=[0, turn, 0]))
        missing = {p['name'] for p in pieces}-{name for name, *_ in placed}
        print(len(placed), 'placements,', 'not used:' if missing else 'every piece used', *sorted(missing))

        def draw(name, pos, target, fov):
            (out/name).unlink(missing_ok=True)
            call('set_camera', pos=pos, target=target, vertical_fov_deg=fov)
            call('capture_photo', out_path=name, width=1600, height=900)
        if finished:
            draw('corner.png', [9.5, 1.7, 3.2], [-1.2, 3.1, -7], 58)
            draw('corner-above.png', [13, 8.5, 6], [-1, 2.6, -8], 42)
            draw('balcony.png', [1.2, 1.7, -1.6], [-2.2, 3.3, -6], 62)
            return
        draw('street.png', [16, 10, 18], [-2.5, 2.2, -4], 45)
        draw('eye-level.png', [7.5, 1.75, 3.6], [-3, 3.2, -6.5], 62)
        draw('market.png', [6, 6, -2], [-7, 1.5, 9.5], 50)
        (out/'street.json').unlink(missing_ok=True)
        call('save_scene', path=str(out/'street.json'))

        call('load_scene', scene=dict(empty, id='sheet', lights={**light('sun', [-6, 10, 14], 2.6, '#fff1dc'), **light('sky', [10, 6, 10], 1, '#dce8ff')}))
        for p in pieces:
            i = p['number']-1
            scale = 2.3/max(p['size'])
            row, column = divmod(i, 7)
            call('add_placement', id=p['name'], asset_id=p['name'], transform=dict(pos=[column*3-9, (3-row)*3-(0 if p['size'][2] > .5 else -.8), 0], rot=[.35 if p['size'][2] < .5 else 0, -.55, 0], scale=[scale]*3))
        draw('pieces.png', [0, 6.6, 30], [0, 5.5, 0], 24)


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:4]))
