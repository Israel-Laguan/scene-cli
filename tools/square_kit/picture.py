"""Draw the pieces of the old squares with Blender, each alone, and then whole squares.

Needs bpy, and the other kits in target/. From the repository root:
    python tools/square_kit/picture.py target/square_kit target/square_pictures [SCENE or NAME...]
"""
from math import pi
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'new_city_kit'))
import draw  # noqa: E402
from draw import OUT, TOOLS, flat, house, look, person, put, sheet, shoot, start  # noqa: E402,F401

CITY = TOOLS.parent/'target/new_city_kit'


class Shelf(draw.Shelf):
    """As in the new city, with `city:` for its pieces."""
    def __missing__(self, name):
        if name.startswith('city:'):
            look.KIT = CITY
            self[name] = look.load(name[5:])
            return self[name]
        return super().__missing__(name)


def alone(name, way=(.62, -1., .36)):
    start(9)
    look.KIT = draw.NEW
    ob = look.load(name)
    put(ob, 0, 0)
    corners = [ob.matrix_world@Vector(c) for c in ob.bound_box]
    low, high = (Vector([f(c[i] for c in corners) for i in range(3)]) for f in (min, max))
    size = max(high-low)
    sheet('sand', [-900, 900], [-900, 900], lambda x, y: -.02, flat('sand', (.36, .34, .31), spots=.4))
    person(high.x+.8, low.y-.2)
    middle = (low+high)/2
    shoot(middle+Vector(way).normalized()*size*1.75, middle, name, (800, 600), 45)


def row(s, names, at, turn, start_, gap=0.):
    """Houses side by side along a street. `at` gives the place for a distance along the front; each name is (piece, width)."""
    u = start_
    for name, wide in names:
        if name:
            x, y = at(u+wide/2)
            put(s[name], x, y, .15, turn)
        u += wide+gap


def square(s, fiesta=False):
    """The main square of Vieja Las Flores, 63 x 42 m. North is +y: the church. East is the town hall."""
    rng = np.random.default_rng(12)
    sheet('ground', [-500, 500], [-400, 500], lambda x, y: -.06, flat('ground', (.30, .26, .21), spots=.4))
    for x in np.arange(-30, 31, 3.):
        for y in np.arange(-19.5, 20, 3.):
            put(s['square-path'], x, y, 0, pi/2 if abs(y) < 4 else 0)
    put(s['square-centre'], 0, 0, .012)
    put(s['bandstand'], 0, 0, .15)
    put(s['lobed-fountain'], -18, 0, .15)
    put(s['bust'], 17, 0, .15, pi/2)
    put(s['flagpoles'], 27.5, 0, .15, pi/2)
    put(s['town-letters'], -14, -19, .15)
    beds = [(x, y) for x in (-25, -17.5, -10, 10, 17.5, 25) for y in (-10.5, 10.5)]
    for i, (x, y) in enumerate(beds):
        if (x, y) in ((-10, 10.5), (17.5, -10.5)):
            put(s['tree-bed'], x, y, .15, i)
            put(s['plant:molle-tree'], x, y, .4, i, 0, (.9,)*3)
            continue
        put(s['square-bed'], x, y, .1, (i % 4)*pi/2)
        put(s[('plant:canary-palm', 'plant:olive-tree', 'plant:molle-young')[i % 3]], x+(.8 if i % 2 else -.6), y, .2, i, 0, (.85,)*3)
    for x in (-25, -17.5, 10, 17.5):
        put(s['iron-bench'], x, -4.9, .15, pi)
        put(s['iron-bench'], x+1, 4.9, .15)
    for x in (-29, -6.5, 6.5, 29):
        for y in (-5.5, 5.5, -18.5, 18.5):
            put(s['globe-lamp'], x, y, .15, x+y)
    # The street round it: 6 m of road, then 3 m of sidewalk before the fronts.
    for x in np.arange(-69, 70, 6.):
        put(s['cobble-street'], x, 24, -.05, pi/2)
        put(s['broken-street' if x in (15, -27) else 'cobble-street'], x, -24, .0 if x in (15, -27) else -.05, pi/2)
    for y in np.arange(-63, 70, 6.):
        if abs(y) > 21 and abs(y) < 27:
            continue
        for x in (-34.5, 34.5):
            put(s['cobble-street'], x, y, -.05)
    for x in np.arange(-69, 70, 3.):
        if not 31.5 < abs(x) < 37.5:
            put(s['old:sidewalk'], x, 28.5)
            put(s['old:sidewalk'], x, -28.5, 0, pi)
    for y in np.arange(-25.5, 26, 3.):
        put(s['old:sidewalk'], 39, y, 0, -pi/2)
        put(s['old:sidewalk'], -39, y, 0, pi/2)
    north = lambda u: (u, 30)
    south = lambda u: (u, -30)
    row(s, (('mud-house', 6), ('brick-block', 6), ('three-shops-house', 9)), north, 0, -31.5)
    put(s['church-two-towers'], 0, 30.6, .2)
    row(s, (('balcony-house', 9), ('arcade-timber', 6), ('broken-house', 6)), north, 0, 10.5)
    row(s, (('old-theatre', 13), ('mud-house', 6), ('balcony-house', 9), ('brick-block', 6)), north, 0, 38)
    row(s, (('balcony-house', 9), ('mud-house', 6), ('arcade-timber', 6), ('brick-block', 6)), north, 0, -66)
    row(s, (('arcade-stone', 6), ('arcade-stone', 6), ('arcade-timber', 6), ('brick-block', 6), ('arcade-stone', 6), ('three-shops-house', 9), ('balcony-house', 9), ('town-hall-new', 15)), south, pi, -31.5)
    row(s, (('arcade-stone', 6), ('town-hall', 21), ('arcade-stone', 6), ('brick-block', 6), ('mud-house', 6)), lambda u: (40.5, u), -pi/2, -18)
    row(s, (('balcony-house', 9), ('arcade-stone', 6), ('three-shops-house', 9), ('brick-block', 6), ('arcade-timber', 6), ('balcony-house', 9)), lambda u: (-40.5, u), pi/2, -25)
    for x, y in ((-31.2, 27.6), (31.2, 27.6), (-31.2, -27.6), (31.2, -27.6)):
        put(s['cable-knot'], x, y, .1)
    for x in (-54, 54, -12, 13):
        put(s['cable-knot'], x, 27.6 if abs(x) > 20 else -27.6, .1)
    for i in range(5):  # what waits at the kerb
        put(s['extra:mototaxi'], 8+i*3.1, 21.9, .05, pi/2)
    put(s['minibus'], 32.6, 9, .05)
    put(s['minibus'], 32.6, 2, .05)
    put(s['old-jeep'], 32.4, -7, .05, .05)
    put(s['rack-pickup'], -22, 22.4, .05, pi/2)
    put(s['rack-pickup'], -32.8, -10, .05, pi)
    hills = lambda x, y: -.1+max(0, y-150)**.9*.55*(1+.35*np.sin(x*.011)+.2*np.sin(x*.027+y*.01))
    sheet('hills', np.linspace(-700, 700, 90), np.linspace(140, 900, 50), hills, flat('hills', (.42, .35, .26), spots=.03))
    if fiesta:
        return
    kinds = ('blanket-market', 'umbrella-stall', 'blanket-market', 'cloth-stall', 'fish-blanket', 'food-table', 'blanket-market', 'beer-tent', 'cloth-stall', 'blanket-market')
    for i, k in enumerate(kinds):
        x = -27+i*4.0
        if abs(x) > 3:
            put(s[k], x, 17.4, .16, pi*(i % 2 == 0)+rng.normal(0, .05))
    for x, y, k, t in ((-5, 26.9, 'grill-cart', .3), (6.5, 26.6, 'balloon-seller', 0), (-7.5, 6.8, 'shoeshine-chair', .8), (7.5, -7.5, 'cargo-tricycle', 2.2), (-3.2, -14, 'umbrella-stall', .1), (4.5, -14, 'food-table', -.1), (27, -17, 'beer-tent', .1), (23, -17, 'beer-tent', -.05)):
        put(s[k], x, y, .16, t)


def plaza():
    """Market day on the main square of Vieja Las Flores."""
    start(28)
    sun = bpy.data.objects['sun']
    sun.rotation_euler, sun.data.color = (.92, 0, .62), (1, .9, .76)
    s = Shelf()
    square(s)
    for x, y in ((-20, 15.2), (-15.2, 15.6), (-12, 15), (-8.6, 14.5), (-7.7, 14.8), (1.5, 13), (3, 20), (-2, 21.5), (.7, 26), (-1.1, 27.5), (9, 15.4), (-5.5, 8.5), (-3, 9.2), (-11.5, 2.2), (-13.5, -1.6), (14, 20), (-24, 13.5)):
        person(x, y)
    shoot((-21, -6.5, 5.6), (3.5, 29, 6.6), 'plaza', (1600, 900), 66)


def town_hall():
    """The east side of the square, from under the trees."""
    start(28)
    sun = bpy.data.objects['sun']
    sun.rotation_euler, sun.data.color = (.95, 0, -.95), (1, .9, .76)
    s = Shelf()
    square(s)
    for x, y in ((24, 2.2), (26, -2.5), (29.5, 4.8), (38.7, -1), (38.9, 3.4), (22, -5.8), (23, -6.1), (30, -3), (25, -14.8)):
        person(x, y)
    shoot((11.5, -4.4, 2.5), (40.5, 1.8, 5.9), 'town-hall-side', (1600, 900), 76)


def fiesta():
    """The night of the fiesta: the stage before the church, the burning tower, the wheel, and only warm light."""
    scene = start(72)
    scene.cycles.max_bounces = 5
    scene.world.node_tree.nodes['Background'].inputs[1].default_value = .05
    bpy.data.objects['sun'].data.energy = .05
    bpy.data.objects['sun'].data.color = (.6, .7, 1)
    scene.view_settings.exposure = .9
    scene.render.threads = 4
    s, rng = Shelf(), np.random.default_rng(5)
    square(s, True)
    put(s['fireworks-tower'], 5.5, 13.5, .15, .5, 0, (1.15,)*3)
    put(s['small-wheel'], -21, 17.3, .15, .35)
    put(s['fiesta-stage'], 27, 17, .2, -.9)
    for x, k in ((-13, 'food-table'), (-9, 'beer-tent'), (-5.2, 'beer-tent'), (-1, 'grill-cart'), (11, 'food-table'), (14.5, 'umbrella-stall')):
        put(s[k], x, 17.8, .16, rng.normal(0, .08))
    put(s['balloon-seller'], -6.8, 11.8, .15)
    for x, y in ((-12, 13), (-10.5, 12.2), (-9.8, 13.1), (-4, 12), (-3.1, 11.1), (0, 10.5), (1.4, 9.7), (2.2, 10.4), (8.8, 10), (9.7, 11.1), (11.3, 9.9), (-15, 14), (-16, 13.1), (5, 8), (6.1, 7.6), (-7.5, 8.4)):
        person(x, y)
    def lamp(x, y, z, watts, colour, r=.3):
        d = bpy.data.lights.new('l', 'POINT')
        d.energy, d.color, d.shadow_soft_size = watts, colour, r
        o = bpy.data.objects.new('l', d)
        o.location = (x, y, z)
        bpy.context.scene.collection.objects.link(o)
    for m in bpy.data.materials:
        m.cycles.emission_sampling = 'NONE'
    for x in (-6.2, 6.2):  # the church is lit from below
        lamp(x, 27.5, .6, 900, (1, .55, .28))
    lamp(0, 26.5, .8, 500, (1, .6, .3))
    for x in (-29, -6.5, 6.5, 29):
        for y in (-5.5, 5.5, 18.5):
            lamp(x, y, 4.5, 160, (1, .72, .42))
    lamp(4.7, 12.3, 7.2, 900, (1, .78, .42), .5)
    for x in (-13, -9, -5.2, 11):
        lamp(x, 17.3, 1.9, 60, (1, .75, .45), .1)
    lamp(-21, 15.5, 4, 220, (1, .7, .4), .6)
    shoot((-16.5, -7.5, 2.9), (1.0, 24, 7.4), 'fiesta', (1600, 900), 72)


def san_pedro():
    """The small square of San Pedro de los Pescadores, where the river meets the desert, in the last sun."""
    scene = start(32)
    sun = bpy.data.objects['sun']
    sun.rotation_euler, sun.data.color, sun.data.energy = (1.12, 0, -.75), (1, .78, .52), 4.2
    s, rng = Shelf(), np.random.default_rng(9)
    far = lambda x, y: -.06+max(0, y-70)**.95*.34*(1+.4*np.sin(x*.009+1)+.15*np.sin(x*.031+y*.02))
    sheet('dust', np.linspace(-600, 600, 90), np.linspace(-80, 900, 90), far, flat('dust', (.56, .44, .31), spots=.25))
    put(s['church-adobe'], 0, 14)
    for x in (-15, -9):
        put(s['atrium-wall'], x-.5, 5)
    for x in (3.8, 9.8):
        put(s['atrium-wall'], x+1, 5)
    put(s['atrium-gate'], -.4, 4.6)
    for y in (8, 14):
        put(s['atrium-wall'], 13.8, y, 0, pi/2)
        put(s['atrium-wall'], -18.5, y, 0, pi/2)
    put(s['chapel-cross'], 8.6, 9.2)
    put(s['saint-peter'], -8.5, -4.5, 0, .35, 0, (1.15,)*3)
    put(s['tree-bed'], 9.5, -3.2)
    put(s['plant:molle-old'], 9.5, -3.2, .4, 1)
    put(s['plant:date-palm'], -14, 10, 0, 2)
    for x, y, k, t in ((-3.8, -2.6, 'fish-blanket', .25), (2.9, 1.6, 'fish-blanket', -.1), (-5.5, 1.8, 'blanket-market', .05), (5.5, -8.0, 'umbrella-stall', -.5), (-12.5, 1.5, 'food-table', .1)):
        put(s[k], x, y, .02, t)
    put(s['cargo-tricycle'], -1.2, -7.2, 0, 2.5)
    put(s['rack-pickup'], 15.5, -7.5, 0, 2.6)
    put(s['iron-bench'], -11.6, -3.4, 0, pi/2)
    put(s['cable-knot'], 17, 2.5)
    row(s, (('mud-house', 6), ('arcade-timber', 6), ('broken-house', 6), ('mud-house', 6)), lambda u: (23, u), -pi/2, -14)
    row(s, (('balcony-house', 9), ('mud-house', 6), ('arcade-timber', 6)), lambda u: (-24, u), pi/2, -6)
    row(s, (('mud-house', 6), ('broken-house', 6), ('mud-house', 6)), lambda u: (u, 24), 0, 20)
    for _ in range(150):
        x, y = rng.uniform(-60, 70), rng.uniform(-10, 90)
        if abs(x) > 30 or y > 45:
            put(s[('plant:tola-shrub', 'plant:ichu-grass')[rng.integers(2)]], x, y, far(x, y), rng.uniform(0, 6))
    for x, y in ((-3.9, -4.6), (-2.7, -4.3), (2.6, -.6), (-.2, 7.5), (.5, 9), (-10.2, 0), (7, -6.1), (-.9, 11.4)):
        person(x, y)
    shoot((-11.5, -14.5, 2.5), (2.2, 9, 3.9), 'san-pedro', (1600, 900), 68)


def iglesia_vieja():
    """The church that the builders made in 2034, with the city that they built behind it."""
    start(28)
    sun = bpy.data.objects['sun']
    sun.rotation_euler, sun.data.color = (.95, 0, .55), (1, .9, .76)
    s, rng = Shelf(), np.random.default_rng(4)
    sheet('ground', [-500, 500], [-300, 700], lambda x, y: -.05, flat('ground', (.33, .30, .26), spots=.3))
    put(s['church-tin'], 0, 12)
    for x in np.arange(-42, 43, 3.):
        for y in np.arange(-7.5, 8, 3.):
            put(s['square-path'], x, y, -.1)
        put(s['old:sidewalk'], x, -10.5, 0, 0)
    for x in np.arange(-42, 43, 6.):
        put(s['cobble-street'], x, -15, -.06, pi/2)
    for x, y, k, t in ((-9, 1, 'square-bed', 0), (9.5, 1.5, 'square-bed', pi), (-16.5, 2, 'square-bed', pi/2)):
        put(s[k], x, y, .02, t)
    put(s['plant:molle-tree'], 9.5, 1.5, .2, 0, 0, (.8,)*3)
    put(s['plant:molle-young'], -16.5, 2, .2, 1)
    for x, y, k, t in ((-4.6, 2.5, 'iron-bench', pi/2), (4.8, -1.5, 'shoeshine-chair', -.5), (-3.9, -5.6, 'grill-cart', .3), (5.3, 5.8, 'balloon-seller', 0), (-12.5, -13.6, 'old-jeep', pi/2), (-5.3, -2, 'globe-lamp', 1), (5, 3.3, 'globe-lamp', 2), (13, -13.5, 'minibus', -pi/2)):
        put(s[k], x, y, .04, t)
    row(s, (('brick-block', 6), ('three-shops-house', 9)), lambda u: (u, 11), 0, 9.5)
    row(s, (('arcade-timber', 6), ('balcony-house', 9), ('brick-block', 6)), lambda u: (u, 11), 0, -30)
    put(s['cable-knot'], 8.2, 9.5)
    for x, y, w, f in ((-34, 52, 4, 8), (-8, 58, 3, 11), (16, 50, 4, 9), (44, 56, 3, 12)):
        draw.flats(CityNames(s), x, y, rng, w, f)
    for x, y, h, w in ((-60, 190, 120, 26), (-15, 240, 170, 30), (38, 210, 140, 24), (80, 260, 190, 34), (-110, 250, 150, 30), (130, 230, 110, 28)):
        bpy.ops.mesh.primitive_cube_add(size=1, location=(x, y, h/2))
        bpy.context.object.scale = (w, w, h)
        bpy.context.object.data.materials.append(flat('tower', (.34, .42, .50), .4))
    for x, y in ((-3.6, -7.4), (-2.9, -7.0), (1, 5), (.2, 7), (4.5, -3.2), (-1.5, 1)):
        person(x, y)
    shoot((-11, -12.2, 2.9), (2.6, 14, 8.6), 'iglesia-vieja', (1600, 900), 70)


class CityNames(dict):
    """The flats of the new city ask for their pieces by plain names."""
    def __init__(self, shelf):
        super().__init__()
        self.shelf = shelf

    def __missing__(self, name):
        return self.shelf[name if ':' in name else 'city:'+name]


SCENES = {'plaza': plaza, 'town-hall-side': town_hall, 'fiesta': fiesta, 'san-pedro': san_pedro, 'iglesia-vieja': iglesia_vieja}

if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[3:] or [*SCENES, *sorted(p.stem for p in draw.NEW.glob('*.glb') if '-lod' not in p.stem)]:
        SCENES.get(name, lambda: alone(name))()
