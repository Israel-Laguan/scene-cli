"""Draw the mining pieces with Blender, each alone and then as scenes: the pit, the plant and the burst pipes.

Needs bpy. From the repository root: python tools/mine_kit/look.py target/mine_kit target/mine_kit_pictures [pit plant NAME...]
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
    start(20)
    ob = load(name)
    put(ob, 0, 0)
    corners = [ob.matrix_world@Vector(c) for c in ob.bound_box]
    low, high = (Vector([f(c[i] for c in corners) for i in range(3)]) for f in (min, max))
    size = max(high-low)
    sheet('sand', [-900, 900], [-900, 900], lambda x, y: -.12, flat('sand', (.42, .35, .28), spots=.4))
    person(high.x+1.0, low.y-.2)
    way = Vector(FROM.get(name, (.75, -1., .34))).normalized()
    middle = (low+high)/2
    shoot(middle+way*size*1.55, middle-Vector((0, 0, size*.03)), name, (900, 675), 45)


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


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for what in sys.argv[3:]:
        dict(pit=pit, plant=plant).get(what, lambda: alone(what))()
