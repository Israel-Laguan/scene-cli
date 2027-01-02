"""Draw the pieces of the new city with Blender, each alone, and then an avenue where they stand between buildings of the old kit.

Needs bpy, and the old kit in target/city_kit_final. From the repository root:
    python tools/new_city_kit/draw.py target/new_city_kit target/new_city_pictures [avenue night station NAME...]
"""
from math import pi
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector
import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS/'plant_kit'))
import look  # noqa: E402
from look import OUT, flat, person, sheet, shoot, start  # noqa: E402

NEW, OLD, PLANTS = look.KIT, TOOLS.parent/'target/city_kit_final', TOOLS.parent/'target/plant_kit'


class Shelf(dict):
    """Loads a piece the first time that it is asked for: `old:wall-window`, `plant:canary-palm` or a name of this kit."""
    def __missing__(self, name):
        kit, _, piece = name.rpartition(':')
        folder = {'old': OLD, 'extra': OLD/'extras', 'plant': PLANTS, '': NEW}[kit]
        if kit in ('old', 'extra'):
            piece = next(p.stem for p in folder.glob('*.glb') if p.stem.split('-', 1)[1] == piece)
        look.KIT = folder
        plain = kit in ('old', 'extra')
        if plain:
            old = set(bpy.data.objects)
            bpy.ops.import_scene.gltf(filepath=str(folder/f'{piece}.glb'))
            self[name] = next(o for o in bpy.data.objects if o not in old and o.type == 'MESH')
            bpy.context.scene.collection.objects.unlink(self[name])
        else:
            self[name] = look.load(piece)
        return self[name]


def put(ob, x, y, z=0., turn=0., tip=0., size=(1, 1, 1)):
    copy = bpy.data.objects.new(ob.name, ob.data)
    copy.matrix_world = Matrix.Translation((x, y, z))@Matrix.Rotation(turn, 4, 'Z')@Matrix.Rotation(-tip, 4, 'Y')@Matrix.Diagonal((*size, 1))@ob.matrix_world
    bpy.context.scene.collection.objects.link(copy)


def alone(name):
    start(9)
    ob = look.load(name)
    hang = {'cable-cabin': 5.5, 'cable-span': 0}.get(name, 0)
    put(ob, 0, 0, hang)
    corners = [ob.matrix_world@Vector(c)+Vector((0, 0, hang)) for c in ob.bound_box]
    low, high = (Vector([f(c[i] for c in corners) for i in range(3)]) for f in (min, max))
    size = max(high-low)
    sheet('sand', [-900, 900], [-900, 900], lambda x, y: -.02, flat('sand', (.36, .34, .31), spots=.4))
    person(high.x+.8, low.y-.2)
    middle = (low+high)/2
    shoot(middle+Vector((.62, -1., .36)).normalized()*size*1.6, middle, name, (640, 480), 45)


def house(s, x, y, rng, wide, floors, turn=0.):
    """A building of the old kit, `wide` modules along x. Its front line is y and it looks to -y, or to +y if turned."""
    at = lambda u: x+u if not turn else x-u
    ground = ['shop-open', 'shop-shutter', 'shop-grille', 'street-door']
    for i in range(wide):
        u = 1.5+i*3
        put(s['old:'+ground[rng.integers(4)]], at(u), y, 0, turn)
        for k in range(1, floors):
            put(s['old:'+('wall-balcony' if rng.random() < .35 else 'wall-window')], at(u), y, k*3, turn)
        put(s['old:parapet'], at(u), y, floors*3, turn)
        back = 1.5 if not turn else -1.5
        for j in range(3):
            put(s['old:roof'], at(u), y+back*(1+2*j), floors*3, turn)
    for k in range(floors):
        for j in range(3):
            d = (1.5+3*j)*(1 if not turn else -1)
            put(s['old:wall-side'], at(0), y+d, k*3, turn-pi/2)
            put(s['old:wall-side'], at(wide*3), y+d, k*3, turn+pi/2)
    put(s['old:water-tank'], at(1.5+3*rng.integers(wide)), y+(4.5 if not turn else -4.5), floors*3)


def street():
    """The avenue: from south to north sidewalk, cars, bus, station, bus, cars, cycle track and sidewalk."""
    s, rng = Shelf(), np.random.default_rng(6)
    sheet('ground', [-400, 400], [-300, 300], lambda x, y: -.03, flat('ground', (.26, .24, .22), spots=.4))
    for x in np.arange(-60, 120, 6):
        for y in (-12, 12):
            put(s['old:road-straight'], x+3, y, 0, pi/2)
        put(s['cycle-track'], x+3, 16.5)
    for x in np.arange(-60, 120, 3):
        for y, t in ((-16.5, pi), (-19.5, pi), (19.5, 0), (22.5, 0)):
            put(s['old:sidewalk'], x+1.5, y, 0, t)
        for y in (-7.5,):
            put(s['old:sidewalk'], x+1.5, y+.0, -.14, 0)
    for x in np.arange(-60, 120, 12):
        put(s['bus-lane'], x+6, 4.5)
        put(s['bus-lane'], x+6, -4.5, 0, pi)
    for x in np.arange(-60, 120, 6):
        put(s['bus-lane-kerb'], x+3, 6.3)
        put(s['bus-lane-kerb'], x+3, -6.15)
    for i in range(9):
        put(s['bus-station'], 9+i*6, 0)
    put(s['bus-station-ramp'], 0, 0)
    put(s['metro-bus'], 30, -4.5)
    put(s['metro-bus'], 74, 4.5, 0, pi)
    for x, w, f in ((-60, 4, 3), (-45, 5, 2), (-27, 4, 3), (-12, 3, 2), (12, 4, 3), (27, 5, 2), (45, 4, 3), (60, 6, 2), (81, 5, 3)):
        house(s, x, 24, rng, w, f)
    for x, w, f in ((-30, 5, 3), (-12, 4, 2), (6, 4, 3), (54, 5, 2), (72, 6, 3), (93, 5, 2)):
        house(s, x+0, -21, rng, w, f, pi)
    # Cable car over the roofs, from the hall on the north side.
    put(s['cable-tower'], -3.5, 32)
    put(s['cable-tower'], 110, 32)
    put(s['cable-span'], 53, 32, 0, 0, 0, (113.5/150, 1, 1))
    put(s['cable-span'], -78, 32)
    for x in (-50, -22, 8, 31, 52, 78, 100):
        z = 24.6-3*(1-((x-53)/56.7)**2) if x > -3 else 24.6-3*(1-((x+78)/75)**2)
        put(s['cable-cabin'], x, 28.8, z)
        put(s['cable-cabin'], x+13, 35.2, z-.1, pi)
    # A plaza with the canopy on the south side.
    for i in range(10):
        for j in range(10):
            put(s['old:plaza-energy'], 23.5+i*3, -22.5-j*3)
    put(s['shade-canopy'], 38, -36.5)
    put(s['play-corner'], 46, -28)
    for x, t in ((-7, 0), (17, 0)):
        put(s['bus-shelter'], x, 20.9, .15, 0)
    put(s['kiosk'], 6.5, 22.2, .15)
    put(s['bike-rack'], 25, 20.3, .15)
    for x in (-14, 12, 33, 42, 51):
        put(s['street-bollards'], x, 19.6, .15)
    put(s['car-charger'], -18, 19.4, .15)
    for x in np.arange(-54, 115, 18):
        put(s['plant:canary-palm'], x, 18.9, .1, x, 0, (.85,)*3)
    for x in np.arange(-52, 115, 15):
        if not 18 < x < 56:
            put(s['plant:molle-young'], x, -17.5, .1, x)
    for x, y in ((3.2, 20.6), (5.4, 19.8), (-8.3, 19.9), (-6.2, 19.8), (12, .5), (16.3, -.6), (28, -25), (33, -27), (41, -30), (18, 19.4)):
        person(x, y)
    return s


def avenue():
    start(28)
    street()
    shoot((-13, 9.5, 2.7), (26, 11.5, 8.6), 'avenue', (1600, 900), 74)


def roofs():
    start(28)
    street()
    shoot((-28, -11, 19), (34, 15, 8.5), 'roofs', (1600, 900), 60)


def station():
    """The cable car station at the top of an old street."""
    start(28)
    s, rng = Shelf(), np.random.default_rng(4)
    sheet('ground', [-300, 300], [-200, 300], lambda x, y: -.03, flat('ground', (.26, .24, .22), spots=.4))
    put(s['cable-station-hall'], 0, 0)
    put(s['cable-station-end'], 16.5, 0)
    put(s['cable-tower'], 48, 0)
    span = s['cable-span']
    put(span, 48+75, 0)
    for x, y, z in ((21, -3.2, 10.5), (34, -3.2, 17.2), (62, -3.2, 23.3), (92, -3.2, 21.9), (28, 3.2, 14.0), (76, 3.2, 22.4)):
        put(s['cable-cabin'], x, y, z)
    for y, turn in ((-3.2, 0), (3.2, 0)):
        a, b_ = Vector((24, y, 10.5)), Vector((45.2, y, 24.3))
        bpy.ops.mesh.primitive_cylinder_add(radius=.035, depth=(b_-a).length, location=(a+b_)/2)
        bpy.context.object.rotation_euler = (b_-a).to_track_quat('Z', 'Y').to_euler()
        bpy.context.object.data.materials.append(flat('rope', (.05, .05, .05)))
    for x in np.arange(-36, 90, 3):
        for y in (-16.5, -13.5):
            put(s['old:plaza-energy'], x+1.5, y)
        put(s['old:sidewalk'], x+1.5, -19.5, 0, 0)
    for x in np.arange(-36, 90, 6):
        put(s['old:road-straight'], x+3, -24, 0, pi/2)
    for x, w, f in ((-36, 4, 3), (-23, 4, 2), (30, 4, 2), (51, 5, 3), (67, 6, 2)):
        house(s, x, -11.5, rng, w, f)
    put(s['kiosk'], -7, -16.5, .1, .15)
    put(s['old:market-stall'], 6.5, -17, .1, .1)
    put(s['bike-rack'], 15, -14.5, .1)
    put(s['street-bollards'], 0, -18.6, .15)
    put(s['plant:molle-tree'], -13, -16.5, .1, 1.)
    for x, y in ((-5.6, -18), (-7.6, -18.6), (1, -14), (2.2, -14.6), (-1, -12.6), (6, -19), (11, -17)):
        person(x, y)
    shoot((-15, -35, 5.2), (14, -2, 9.2), 'station', (1600, 900), 62)


def high_rise(s, x, y, nx, ny, floors, style, top=True):
    """A tower of the new kit. `floors` is a list from the ground up: l lobby, w wall, f fins, g garden, s sky garden. `style` picks the ground floor."""
    hx, hy = nx*1.5+3, ny*1.5+3
    for k in range(4):
        n, half, deep = (nx, hx, hy) if k % 2 == 0 else (ny, hy, hx)
        turn = k*pi/2
        c, t = np.cos(turn), np.sin(turn)
        spot = lambda u, v: (x+u*c-v*t, y+u*t+v*c)
        z = 0
        for i, kind in enumerate(floors):
            high = 8 if kind in 'ls' else 4
            put(s[{'l': 'tower-lobby-corner', 's': 'sky-garden-corner'}.get(kind, 'tower-corner')], *spot(half-1.5, -deep+1.5), z, turn)
            skip = ()
            if kind == 'l' and k == 0:
                mid = (n-2)//2
                put(s['tower-entrance'], *spot((mid+1-n/2)*3, -deep), z, turn)
                skip = (mid, mid+1)
            for j in range(n):
                if j in skip:
                    continue
                name = {'l': 'tower-boutique' if style == 'shops' else 'tower-lobby', 's': 'sky-garden', 'f': 'tower-wall-fins', 'g': 'tower-wall-garden' if (j+i+k) % 2 else 'tower-wall'}.get(kind, 'tower-wall-lit' if (j*7+i*13+k*5+nx*ny) % 11 in (0, 4) else 'tower-wall')
                put(s[name], *spot((j+.5-n/2)*3, -deep), z, turn)
            z += high
        if top:
            put(s['tower-crown-corner'], *spot(half-1.5, -deep+1.5), z, turn)
            for j in range(n):
                put(s['tower-crown'], *spot((j+.5-n/2)*3, -deep), z, turn)
    return z


def district():
    """Three towers round the plaza of the kinetic floor, with a walkway from one to the other."""
    s, rng = Shelf(), np.random.default_rng(9)
    sheet('ground', [-500, 500], [-400, 500], lambda x, y: -.03, flat('ground', (.20, .20, .20), spots=.4))
    high_rise(s, -24, 30, 4, 4, 'l'+'www'+'g'+'wwww'+'s'+'wwwwww'+'g'+'wwww', 'lobby')
    high_rise(s, 24, 36, 6, 4, 'l'+'ffffffff'+'s'+'ffffffffff', 'shops')
    high_rise(s, 2, 84, 4, 4, 'l'+'w'*12+'s'+'w'*16, 'lobby')
    high_rise(s, -70, 70, 5, 4, 'l'+'f'*9+'s'+'w'*8, 'shops')
    high_rise(s, 78, 74, 4, 5, 'l'+'w'*8+'s'+'g'+'w'*7, 'shops')
    for i in range(20):
        for j in range(10):
            x, y = -28.5+i*3, -13.5+j*3
            if i == 10:
                put(s['water-channel'], x, y, 0, pi/2)
            else:
                put(s['kinetic-floor'], x, y)
    for x in np.arange(-73.5, 90, 3):
        put(s['pale-sidewalk'], x, -16.5)
    for x in np.arange(-72, 90, 6):
        put(s['old:road-straight'], x, -21, 0, pi/2)
        put(s['old:road-straight'], x, -27, 0, pi/2)
    for x, y in ((-20, -9), (-11, -9), (9, -9), (18, -9), (27, -9), (-20, 3), (-11, 3), (9, 5), (18, 5)):
        put(s['glow-tree'], x, y, .15, x+y)
    for x in np.arange(-26, 34, 15):
        put(s['sensor-pole'], x, -13.2, .15)
    for x in np.arange(-61, 80, 12):
        put(s['light-banner'], x, -15.2, .15, .0)
    for i in range(4):
        put(s['raised-walkway'], -9+i*6, 31)
    put(s['walkway-leg'], -3, 31)
    put(s['walkway-leg'], 9, 31)
    put(s['bus-shelter'], -34, -15.6, .15, pi)
    for x, y in ((-5, -6), (-3.8, -6.4), (4.5, 2), (13, 0), (14, .6), (-16, 6), (22, 9), (-30, -15.4), (6, -11), (-24, 13)):
        person(x, y)
    return s


def plaza():
    start(20)
    district()
    shoot((-6.5, -24.5, 2.6), (3.5, 22, 15.5), 'plaza', (1600, 900), 72)


def plaza_night():
    """The same place after dark: only the lights of the pieces themselves, and a little blue from the sky."""
    scene = start(64)
    scene.cycles.max_bounces = 5
    back = scene.world.node_tree.nodes['Background']
    back.inputs[1].default_value = .035
    bpy.data.objects['sun'].data.energy = .03
    district()
    scene.view_settings.exposure = 1.1
    scene.render.threads = 4
    for m in bpy.data.materials:  # so many small lights are only found by chance, which is much faster
        m.cycles.emission_sampling = 'NONE'
    shoot((-6.5, -24.5, 2.6), (3.5, 22, 15.5), 'plaza-night', (1440, 810), 72)


def flats(s, x, y, rng, wide, floors, turn=0.):
    """A plain block of flats, `wide` modules of 6 m, 12 m deep. Its front is at y."""
    c, t = np.cos(turn), np.sin(turn)
    spot = lambda u, v: (x+u*c-v*t, y+u*t+v*c)
    for i in range(wide):
        put(s['flat-ground'], *spot((i+.5-wide/2)*6, 0), 0, turn)
    for k in range(1, floors):
        for i in range(wide*2):
            put(s['flat-balcony' if rng.random() < .55 else 'flat-balcony-closed'], *spot((i+.5-wide)*3, 0), k*3, turn)
    for i in range(wide*2):
        put(s['flat-roof-edge'], *spot((i+.5-wide)*3, 0), floors*3, turn)
        for j in range(4):
            put(s['old:roof'], *spot((i+.5-wide)*3, 1.5+j*3), floors*3, turn)
    for k in range(floors):
        for j in range(4):
            put(s['flat-side'], *spot(-wide*3, 1.5+j*3), k*3, turn-pi/2)
            put(s['flat-side'], *spot(wide*3, 1.5+j*3), k*3, turn+pi/2)
    for i in range(wide):
        put(s['old:water-tank'], *spot((i+.5-wide/2)*6, 6), floors*3)


def market_inside():
    """Inside the new Mercado Central at noon."""
    start(26).view_settings.exposure = .8
    s, rng = Shelf(), np.random.default_rng(3)
    sheet('ground', [-200, 200], [-200, 200], lambda x, y: -.1, flat('ground', (.22, .21, .2), spots=.4))
    for i in range(8):
        put(s['market-hall'], i*6, 0)
        put(s['market-front-sign' if i == 4 else 'market-front'], i*6, -9.2)
    put(s['market-gable'], -3.2, 0)
    for i in range(14):
        x = 1+i*3.1
        put(s['fruit-stall'], x, 3.9, .15, 0)
        put(s['fruit-stall'], x+.4, -4.4, .15, pi)
    for i in range(6):
        put(s['market-kitchen'], 2+i*3.3, 7.9, .15)
    for i in range(5):
        put(s['old:market-counter'], 3+i*3.1, -.2, .15)
    for x, y in ((4.6, 1.3), (6.5, -2.0), (9.5, 1.6), (12, -1.9), (3.2, 1.9), (17, 1.1), (21, -1.5), (26, 1.2)):
        person(x, y)
    shoot((-2.2, .9, 2.35), (18, .2, 3.3), 'market-inside', (1600, 900), 76)


def barrio():
    """A street of a growing barrio: half houses that families have filled, one proud front, flats behind, the library on its hill."""
    start(18)
    s, rng = Shelf(), np.random.default_rng(5)
    hill = lambda x, y: -.04+max(0, min(9, (y-34)*.6))*max(0, min(1, (x-8)/10))
    sheet('ground', np.linspace(-120, 180, 101), np.linspace(-60, 160, 90), hill, flat('ground', (.36, .30, .24), spots=.35))
    for x in np.arange(-42, 90, 6):
        put(s['old:road-straight'], x+3, -6, 0, pi/2)
    for x in np.arange(-42, 90, 3):
        put(s['old:sidewalk'], x+1.5, -1.5)
        put(s['old:sidewalk'], x+1.5, -10.5, 0, pi)
    kinds = ('brick', 'timber', 'yard', 'brick', 'timber', 'brick')
    for i, x in enumerate((-33, -27, -21, -15, 9, 15, 21, 27, 33)):
        put(s['half-house'], x, 3.2, .15)
        put(s['infill-'+kinds[i % 6]], x, 3.2, .15)
    put(s['show-front'], -3, 1.2, .15)
    flats(s, -24, 22, rng, 4, 7)
    flats(s, -1, 25, rng, 2, 8)
    put(s['library-rock'], 31, 60, 9.1, .25)
    put(s['water-tower'], 47, 54, 8.9)
    for i in range(3):
        put(s['school-bay'], 52+i*6, 8, 0)
    put(s['school-gate'], 46, 0, .0)
    put(s['ambulance'], 15, -7.6, .05, pi/2)
    put(s['kiosk'], 6, -.9, .15)
    put(s['old:market-stall'], -11, -1.2, .15)
    put(s['cable-tower'], 40, 24)
    put(s['cable-span'], -35, 24)
    put(s['cable-span'], 115, 24, 9)
    for x in (-30, -8, 14, 30):
        put(s['cable-cabin'], x, 20.8, 24.6-3*(1-((x+35)/75)**2))
        put(s['cable-cabin'], x+9, 27.2, 24.5-3*(1-((x+44)/75)**2), pi)
    for x in (-36, -18, 2, 24, 38):
        put(s['plant:molle-young' if x % 4 else 'plant:molle-tree'], x, -11.5, .1, x)
    for x, y in ((3.5, -1.4), (-9, -2.2), (-5, -.8), (12.5, -1), (18, -1.8), (45, -1.3), (46.5, -1.7), (-18, -1.2), (25, -1.0)):
        person(x, y)
    shoot((45, -17, 5.6), (13, 17, 9.0), 'barrio', (1600, 900), 66)


def under_metro():
    """The camp below the metro, with the towers of the Financial District behind it, at dusk."""
    scene = start(36)
    back = scene.world.node_tree.nodes['Background']
    back.inputs[1].default_value = .32
    sun = bpy.data.objects['sun']
    sun.data.energy, sun.data.color = .7, (1, .62, .38)
    sun.rotation_euler = (1.35, 0, -1.1)
    for m in bpy.data.materials:
        m.cycles.emission_sampling = 'NONE'
    s = Shelf()
    sheet('ground', [-300, 300], [-200, 400], lambda x, y: -.03, flat('ground', (.17, .165, .16), spots=.5))
    for i in range(-3, 7):
        put(s['extra:metro-track'], i*12+6, 1.5)
    put(s['extra:metro-train'], 22, 1.5)
    put(s['street-camp'], -1, -.5, .0, .1)
    put(s['street-camp'], 14, 1.2, .0, pi+.2)
    for x in np.arange(-42, 90, 3):
        put(s['pale-sidewalk'], x, 9)
    for x in np.arange(-42, 90, 6):
        put(s['old:road-straight'], x, 13.5, 0, pi/2)
    for i in range(20):
        for j in range(4):
            put(s['kinetic-floor'], -28+i*3, 18+j*3)
    high_rise(s, -16, 52, 4, 4, 'l'+'www'+'g'+'wwww'+'s'+'wwwwww', 'lobby')
    high_rise(s, 26, 56, 6, 4, 'l'+'ffffffff'+'s'+'ffffff', 'shops')
    high_rise(s, 3, 98, 4, 4, 'l'+'w'*12+'s'+'w'*12, 'lobby')
    for x in (-20, -8, 4, 16, 28):
        put(s['light-banner'], x, 10.6, .15)
        put(s['glow-tree'], x+6, 20, .15, x)
    for x, y in ((3.3, -2.0), (-4.9, 1.6), (9, 9.2), (10.2, 9.4)):
        person(x, y)
    lamp = bpy.data.objects.new('fire', bpy.data.lights.new('fire', 'POINT'))
    lamp.data.energy, lamp.data.color, lamp.data.shadow_soft_size = 160, (1, .45, .15), .25
    lamp.location = (.62, -1.5, 1.25)
    scene.collection.objects.link(lamp)
    for m in bpy.data.materials:
        m.cycles.emission_sampling = 'NONE'
    scene.view_settings.exposure = .9
    shoot((-4.5, -12.0, 1.9), (2.6, 14, 5.0), 'under-metro', (1600, 900), 62)


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for what in sys.argv[3:]:
        {'avenue': avenue, 'roofs': roofs, 'station': station, 'plaza': plaza, 'plaza-night': plaza_night, 'market-inside': market_inside, 'barrio': barrio, 'under-metro': under_metro}.get(what, lambda: alone(what))()
