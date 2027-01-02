"""Draw the mining pieces with Blender, each alone and then as scenes.

Needs bpy. From the repository root: python tools/mine_kit/look.py target/mine_kit target/mine_kit_pictures [pit plant works old NAME...]
"""
from math import cos, pi, radians, sin
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'plant_kit'))
from look import KIT, OUT, flat, load, person, sheet, shoot, start  # noqa: E402

FROM = {'ore-dome': (.62, -1., .32), 'haul-road': (.55, -.8, .55), 'pit-bench': (.5, -1., .35), 'old-adit': (.38, -1., .3), 'pipe-rack-burst': (.35, -1., .3)}


def put(ob, x, y, z=0., turn=0., tip=0.):
    """A copy of a piece. `tip` leans it up along its own x axis."""
    copy = bpy.data.objects.new(ob.name, ob.data)
    copy.matrix_world = Matrix.Translation((x, y, z))@Matrix.Rotation(turn, 4, 'Z')@Matrix.Rotation(-tip, 4, 'Y')@ob.matrix_world
    bpy.context.scene.collection.objects.link(copy)
    return copy


def alone(name):
    start(10)
    ob = load(name)
    put(ob, 0, 0)
    corners = [ob.matrix_world@Vector(c) for c in ob.bound_box]
    low, high = (Vector([f(c[i] for c in corners) for i in range(3)]) for f in (min, max))
    size = max(high-low)
    sheet('sand', [-900, 900], [-900, 900], lambda x, y: -.12, flat('sand', (.42, .35, .28), spots=.4))
    person(high.x+1.0, low.y-.2)
    way = Vector(FROM.get(name, (.75, -1., .34))).normalized()
    middle = (low+high)/2
    shoot(middle+way*size*1.55, middle-Vector((0, 0, size*.03)), name, (640, 480), 45)


def pit():
    """Three steps of the wall, a ramp, and the truck that climbs it."""
    start(28)
    kit = {n: load(n) for n in ('pit-bench', 'haul-road', 'haul-truck')}
    for k in range(5):
        for i in range(-5, 7):
            put(kit['pit-bench'], i*24+(k % 2)*7, 18+k*14.4, k*15)
    for i in range(-5, 7):
        put(kit['haul-road'], i*24, -8)
    put(kit['haul-truck'], 6, -5, .2, -pi/2+.06)
    put(kit['haul-truck'], 78, -12, .2, pi/2)
    person(-3.5, -14.5)
    sheet('floor', [-400, 400], [-300, -25], lambda x, y: -.5, flat('floor', (.42, .36, .30), spots=.3))
    shoot((-16, -23.5, 3.4), (9, 2, 8.2), 'pit', (1600, 900), 58)


def plant():
    """The conveyor climbs on its legs to the dome, and the pipe rack runs below."""
    start(28)
    kit = {n: load(n) for n in ('ore-dome', 'conveyor-gallery', 'conveyor-trestle', 'pipe-rack', 'haul-truck')}
    sheet('sand', np.linspace(-500, 900, 80), np.linspace(-300, 900, 70), lambda x, y: -.1+max(0, y-260)**.8*.9*(1+.25*sin(x*.012)+.12*sin(x*.035+y*.02)), flat('sand', (.44, .36, .28), spots=.08))
    put(kit['ore-dome'], 0, 0)
    tip = radians(11.5)
    for i in range(20):
        d = 11+i*12
        x, z = 6+d*cos(tip), 47.6-d*sin(tip)
        put(kit['conveyor-gallery'], x, 0, z, 0, -tip)
        if i % 3 == 2 and z > 6 and x > 60:
            k = (z-.1)/18
            leg = put(kit['conveyor-trestle'], x, 0, 0)
            leg.matrix_world = Matrix.Translation((x, 0, 0))@Matrix.Diagonal((1+max(0, k-1)*.35, 1+max(0, k-1)*.35, k, 1))@kit['conveyor-trestle'].matrix_world
    for i in range(14):
        put(kit['pipe-rack'], 70+i*12, -46)
    put(kit['haul-truck'], 84, -64, 0, -2.2)
    person(104, -72)
    shoot((134, -96, 6), (48, 4, 19), 'plant', (1600, 900), 56)


def works():
    """The lithium plant: halls, mills, tanks, thickener and ponds, with the train in front."""
    start(24)
    kit = {n: load(n) for n in ('mill-shed', 'transfer-tower', 'conveyor-gallery', 'thickener', 'flotation-row', 'cone-tank', 'autoclave', 'pipe-rack', 'brine-pond', 'lined-pond',
                                'mine-track', 'ore-wagon', 'tank-wagon', 'mine-pickup', 'dump-slope', 'iron-chimney')}
    sheet('sand', np.linspace(-600, 700, 70), np.linspace(-200, 1100, 60), lambda x, y: -.05+max(0, y-330)**.85*.8*(1+.25*sin(x*.012)+.12*sin(x*.03+y*.02)), flat('sand', (.44, .36, .28), spots=.08))
    for i in range(4):
        put(kit['mill-shed'], -30+i*24, 62)
    put(kit['transfer-tower'], 62, 66)
    for i in range(8):
        put(kit['conveyor-gallery'], 72+i*11.6, 66, 10+i*2.3, 0, radians(11))
    put(kit['flotation-row'], -20, 38)
    put(kit['thickener'], 26, 26, 0, radians(200))
    put(kit['autoclave'], -56, 30, 0, .1)
    for i in range(4):
        put(kit['cone-tank'], -38+i*4.2, 24)
    for i in range(11):
        put(kit['pipe-rack'], -66+i*12, -2)
    for i, j in ((0, 0), (1, 0), (0, 1), (1, 1)):
        put(kit['brine-pond'], 84+i*52, -4+j*36)
    for i in range(-10, 18):
        put(kit['mine-track'], i*12, -22)
    for i in range(6):
        put(kit['ore-wagon' if i < 4 else 'tank-wagon'], -44+i*12.9, -22)
    for i in range(-5, 8):
        put(kit['dump-slope'], i*48, 210)
    put(kit['mine-pickup'], 8, -33, 0, 1.9)
    person(4, -32)
    shoot((-22, -62, 24), (22, 20, 7), 'works', (1600, 900), 62)


def old():
    """The old works above the town: the shed, the chimney, painted blocks along the stair, and the dump behind."""
    start(24)
    kit = {n: load(n) for n in ('old-works-shed', 'iron-chimney', 'company-block', 'outdoor-stair', 'high-town-house', 'roofless-house', 'dump-slope', 'old-adit', 'ore-cart', 'stone-mill', 'mina-box-sign')}
    hill = lambda x, y: max(0, min(18, (y-6)*.5))-.05
    sheet('ground', np.linspace(-140, 160, 90), np.linspace(-90, 60, 90), hill, flat('ground', (.42, .31, .22), spots=.3))
    sheet('top', np.linspace(-500, 500, 30), np.linspace(60, 130, 8), lambda x, y: 17.95, flat('top', (.42, .31, .22), spots=.3))
    for i in range(3):
        put(kit['outdoor-stair'], 0, 12+i*12, i*6)
    for i, (x, y) in enumerate(((-18, 13), (18, 15), (-18, 31), (18, 33))):
        put(kit['company-block'], x, y, max(0, (y-10)*.5))
    put(kit['old-works-shed'], 52, 62, 18)
    put(kit['old-works-shed'], 76, 62, 18)
    put(kit['iron-chimney'], 36, 74, 18)
    for i, (x, y, t) in enumerate(((-30, -8, .1), (-21, -10, -.1), (-38, -6, .2), (24, -8, -.15), (33, -9, .1))):
        put(kit['high-town-house'], x, y, 0, t)
    put(kit['roofless-house'], 46, -7, 0, .2)
    for i in range(-5, 6):
        put(kit['dump-slope'], i*48, 175, 17)
    put(kit['ore-cart'], 7, -15, 0, .7)
    put(kit['stone-mill'], 14, -14)
    put(kit['mina-box-sign'], -9, -16, 0, .2)
    person(2, -12)
    shoot((-3, -45, 7), (9, 20, 15), 'old', (1600, 900), 60)


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for what in sys.argv[3:]:
        dict(pit=pit, plant=plant, works=works, old=old).get(what, lambda: alone(what))()
