"""Grey first shapes of the Las Flores street kit: 25 pieces on a 3 m grid.

Needs Blender as a Python module (pip install bpy). From the repository root:
    python tools/city_kit/blockout.py target/city_kit

Written in Blender axes: Z up, and the front looks at -Y. In the GLB that is Y up and +Z.
Walls start at the wall line y = 0 and go back. Ground and corner pieces have their origin in the middle of the tile.
"""
import json
from math import cos, pi, radians, sin
from pathlib import Path
import sys

import bpy

M, FLOOR, THICK, CURB = 3.0, 3.0, 0.2, 0.15
GREYS = dict(road=.16, paint=.8, paving=.42, wall=.62, base=.34, brick=.48, steel=.25, glass=.08, tarp=.55, tile=.75, plastic=.12, glow=.9)


class Piece:
    def __init__(self):
        self.points, self.faces, self.kinds = [], [], []

    def solid(self, points, faces, kind):
        first = len(self.points)
        self.points += points
        self.faces += [[first+i for i in f] for f in faces]
        self.kinds += [kind]*len(faces)

    def box(self, x, y, z, kind):
        p = [(a, b, c) for c in z for b in y for a in x]
        self.solid(p, [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)], kind)

    def prism(self, ring, z, kind):
        """A flat outline, counter-clockwise from above, raised from z[0] to z[1]."""
        n = len(ring)
        sides = [(i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n)]
        self.solid([(*p, h) for h in z for p in ring], [tuple(reversed(range(n))), tuple(range(n, 2*n)), *sides], kind)

    def taper(self, front, back, kind):
        """Join two outlines with the same number of points."""
        n = len(front)
        self.solid([*front, *back], [tuple(range(n)), tuple(reversed(range(n, 2*n))), *[(i, i+n, (i+1) % n+n, (i+1) % n) for i in range(n)]], kind)

    def rod(self, a, b, r, kind, sides=8):
        """A round bar between two points."""
        from mathutils import Vector
        a, b = Vector(a), Vector(b)
        u = (b-a).orthogonal().normalized()
        v = (b-a).normalized().cross(u)
        ring = [(u*cos(2*pi*i/sides)+v*sin(2*pi*i/sides))*r for i in range(sides)]
        n = sides
        self.solid([tuple(c+p) for c in (a, b) for p in ring],
                   [tuple(reversed(range(n))), tuple(range(n, 2*n)), *[(i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n)]], kind)

    def lathe(self, outline, kind, sides=24):
        """Turn (radius, height) pairs, from the bottom up, around the Z axis."""
        points = [(r*cos(2*pi*i/sides), r*sin(2*pi*i/sides), z) for r, z in outline for i in range(sides)]
        faces = [(k*sides+i, k*sides+(i+1) % sides, (k+1)*sides+(i+1) % sides, (k+1)*sides+i) for k in range(len(outline)-1) for i in range(sides)]
        self.solid(points, [tuple(reversed(range(sides))), *faces, tuple(range(len(points)-sides, len(points)))], kind)

    def bend(self, r, z, kind, start=0, end=90, steps=12, centre=(-M/2, M/2)):
        """Part of a round wall between the radii r[0] and r[1]. 0 degrees is the front, 90 the right side."""
        def at(radius, k):
            t = radians(-90+start+(end-start)*k/steps)
            return centre[0]+radius*cos(t), centre[1]+radius*sin(t)
        for k in range(steps):
            self.prism([at(r[1], k), at(r[1], k+1), at(r[0], k+1), at(r[0], k)], z, kind)

    def wall(self, hole=None, height=FLOOR, kind='wall'):
        """A module of wall with one hole (x0, x1, z0, z1)."""
        y = (0, THICK)
        if not hole:
            return self.box((-M/2, M/2), y, (0, height), kind)
        a, b, c, d = hole
        self.box((-M/2, a), y, (0, height), kind)
        self.box((b, M/2), y, (0, height), kind)
        if c > 0:
            self.box((a, b), y, (0, c), kind)
        if d < height:
            self.box((a, b), y, (d, height), kind)

    def skirt(self, *spans):
        """The darker band at the foot of a wall."""
        for span in spans:
            self.box(span, (-.015, 0), (0, .9), 'base')

    def window(self, x0, x1, z0, z1):
        self.box((x0, x1), (.09, .11), (z0, z1), 'glass')
        for x in (x0+.025, (x0+x1)/2, x1-.025):
            self.box((x-.025, x+.025), (.07, .13), (z0, z1), 'steel')
        for z in (z0+.025, z1-.025):
            self.box((x0, x1), (.07, .13), (z-.025, z+.025), 'steel')


def road(p, *lines):
    p.box((-M, M), (-M, M), (-.1, 0), 'road')
    for x, y in lines:
        p.box(x, y, (0, .004), 'paint')


def road_straight(p):
    road(p, ((-1, 1), (-.06, .06)), *[((-M, M), (s*2.9-.05, s*2.9+.05)) for s in (-1, 1)])


def road_crossing(p):
    # Bars of 0.5 m with gaps of 0.5 m, 3 m long in the direction of the traffic.
    road(p, *[((-1.5, 1.5), (-2.75+i, -2.25+i)) for i in range(6)])


def road_junction(p):
    road(p)
    p.lathe([(.33, 0), (.33, .006)], 'steel')


def sidewalk(p):
    p.box((-M/2, M/2), (-M/2+.15, M/2), (0, CURB), 'paving')
    p.box((-M/2, M/2), (-M/2, -M/2+.15), (-.1, CURB), 'base')


def sidewalk_corner(p):
    """The curb is a quarter circle of 3 m. The road fills the rest of the tile."""
    p.box((-M/2, M/2), (-M/2, M/2), (-.1, 0), 'road')
    ramp = (38, 52)
    for a, b, n in ((0, ramp[0], 5), (ramp[1], 90, 5)):
        p.bend((.02, 2.85), (0, CURB), 'paving', a, b, n)
        p.bend((2.85, M), (0, CURB), 'base', a, b, n)
    # A ramp of 1.25 m falls 0.15 m, which is 12 %.
    p.bend((.02, 1.75), (0, CURB), 'paving', *ramp, 2)
    at = lambda r, d: (-M/2+r*cos(radians(d-90)), M/2+r*sin(radians(d-90)))
    (a, b), (c, d) = [[at(r, t) for t in ramp] for r in (1.75, M)]
    p.solid([(*a, 0), (*b, 0), (*d, 0), (*c, 0), (*a, CURB), (*b, CURB)], [(0, 1, 2, 3), (4, 3, 2, 5), (0, 4, 5, 1), (0, 3, 4), (1, 5, 2)], 'tile')


def plaza_energy(p):
    """Triangles of 0.5 m in a steel frame, in a paved tile."""
    p.box((-M/2, M/2), (-M/2, M/2), (0, CURB-.01), 'paving')
    for a, b in ((-1.5, -1.0), (1.0, 1.5)):
        p.box((a, b), (-M/2, M/2), (CURB-.01, CURB), 'paving')
        p.box((-1, 1), (a, b), (CURB-.01, CURB), 'paving')
    for s in (-1, 1):
        p.box((s*.98-.02, s*.98+.02), (-1, 1), (CURB-.01, CURB+.004), 'steel')
        p.box((-.96, .96), (s*.98-.02, s*.98+.02), (CURB-.01, CURB+.004), 'steel')
    side = .48
    for i in range(4):
        for j in range(4):
            x, y, g = -.96+i*side, -.96+j*side, .012
            p.prism([(x+g, y+g), (x+side-2*g, y+g), (x+g, y+side-2*g)], (CURB-.01, CURB), 'glass')
            p.prism([(x+side-g, y+2*g), (x+side-g, y+side-g), (x+2*g, y+side-g)], (CURB-.01, CURB), 'tile')


SHOP = (-1.2, 1.2, 0, 2.4)


def shutter_rails(p):
    for s in (-1, 1):
        p.box((s*1.2-.03, s*1.2+.03), (.02, .085), (0, 2.4), 'steel')


def shop_open(p):
    p.wall(SHOP)
    p.skirt((-1.5, -1.2), (1.2, 1.5))
    shutter_rails(p)
    p.rod((-1.2, .24, 2.58), (1.2, .24, 2.58), .17, 'steel', 16)
    p.box((-1.17, 1.17), (.03, .06), (2.28, 2.4), 'steel')
    p.box((-1.15, .25), (.25, .75), (0, .95), 'glass')
    p.box((-1.17, .27), (.23, .77), (.95, 1.0), 'steel')


def shop_shutter(p):
    p.wall(SHOP)
    p.skirt((-1.5, -1.2), (1.2, 1.5))
    shutter_rails(p)
    for i in range(29):
        z = .08+i*.08
        p.solid([(x, y, h) for x in (-1.17, 1.17) for y, h in ((.07, z), (.035, z+.02), (.035, z+.06), (.07, z+.08))],
                [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], 'steel')
    p.box((-1.17, 1.17), (.02, .08), (0, .08), 'base')


def shop_grille(p):
    a, b, c, d = hole = (-.75, .75, .9, 2.1)
    p.wall(hole)
    p.skirt((-1.5, 1.5))
    p.window(*hole)
    p.box((a-.05, b+.05), (-.12, .09), (c-.06, c), 'base')
    hatch = (-.14, .14, c, c+.28)
    for i in range(14):
        x = a+.04+i*(b-a-.08)/13
        p.box((x-.007, x+.007), (-.1, -.086), (hatch[3] if hatch[0] < x < hatch[1] else c, d), 'steel')
    for z in (c+.28, 1.6, d-.02):
        p.box((a, b), (-.1, -.08), (z-.01, z+.01), 'steel')
    for x in (a, b):
        for z in (c+.28, d-.02):
            p.box((x-.01, x+.01), (-.1, 0), (z-.01, z+.01), 'steel')


def street_door(p):
    hole = (-.5, .5, 0, 2.7)
    p.wall(hole)
    p.skirt((-1.5, -.5), (.5, 1.5))
    p.box((-.5, .5), (.1, .15), (.15, 2.15), 'base')
    p.box((-.5, .5), (.06, .18), (2.15, 2.22), 'steel')
    p.box((-.5, .5), (.11, .12), (2.22, 2.7), 'glass')
    for i in range(7):
        p.box((-.42+i*.14-.007, -.42+i*.14+.007), (.06, .075), (2.22, 2.7), 'steel')
    for s in (-1, 1):
        for z in ((.35, 1.0), (1.15, 1.95)):
            p.box((s*.23-.16, s*.23+.16), (.08, .1), z, 'steel')
    p.box((-.6, .6), (-.3, .2), (0, .15), 'paving')
    p.box((.8, .985), (-.085, 0), (1.3, 1.6), 'steel')


def round_wall(p, openings, upper):
    """A quarter circle of 3 m. `openings` are (first degree, last degree, bottom, top), side by side flat panes."""
    edge = 0
    for a, b, c, d in openings:
        if a > edge:
            p.bend((M-THICK, M), (0, FLOOR), 'wall', edge, a, max(1, round((a-edge)/7.5)))
        n = max(1, round((b-a)/7.5))
        if c > 0:
            p.bend((M-THICK, M), (0, c), 'wall', a, b, n)
        p.bend((M-THICK, M), (d, FLOOR), 'wall', a, b, n)
        p.bend((M-.12, M-.1), (c, d), 'glass' if upper else 'base', a, b, n)
        for k in range(n+1):
            t = radians(-90+a+(b-a)*k/n)
            x, y = -M/2+(M-.11)*cos(t), M/2+(M-.11)*sin(t)
            p.rod((x, y, c), (x, y, d), .025, 'steel', 4)
        edge = b
    p.bend((M-THICK, M), (0, FLOOR), 'wall', edge, 90, max(1, round((90-edge)/7.5)))


def corner_ground(p):
    round_wall(p, [(33.75, 56.25, 0, 2.3)], False)
    for a, b in ((0, 33.75), (56.25, 90)):
        p.bend((M, M+.015), (0, .9), 'base', a, b, 5)


def corner_upper(p):
    round_wall(p, [(22.5, 67.5, .95, 2.25)], True)
    p.bend((M, M+.08), (0, .12), 'base')
    p.bend((M, M+.06), (.87, .95), 'base', 15, 75, 8)
    p.bend((M, M+.06), (2.25, 2.33), 'base', 15, 75, 8)


def wall_window(p):
    hole = (-.7, .7, .95, 2.15)
    p.wall(hole)
    p.window(*hole)
    p.box((-.78, .78), (-.05, .07), (.88, .95), 'base')


def wall_balcony(p):
    """A solid front with quarter-round ends. It stands out 0.9 m."""
    hole = (-.45, .45, .15, 2.25)
    p.wall(hole)
    p.window(*hole)
    r, out, w = .6, .9, 1.35

    def outline(inset):
        e, s, t = r-inset, w-inset, out-inset
        right = [(s-e+e*sin(radians(a)), -t+e-e*cos(radians(a))) for a in range(0, 91, 15)]
        left = [(-x, y) for x, y in reversed(right)]
        return [(-s, 0), *left, *right, (s, 0)]
    p.prism(outline(0), (0, .15), 'base')
    outer, inner = outline(0), outline(.1)
    for i in range(len(outer)-1):
        p.prism([outer[i], outer[i+1], inner[i+1], inner[i]], (.15, .95), 'wall')
    for (a, b), (c, d) in zip(inner, inner[1:]):
        if (a, b) != (c, d):
            p.rod((a*1.03, b*1.03, 1.15), (c*1.03, d*1.03, 1.15), .02, 'steel', 6)


def wall_side(p):
    """Raw brick in a concrete frame, with a pipe, a flue and cables added later."""
    p.box((-1.25, 1.25), (.02, THICK), (0, 2.75), 'brick')
    # The ends lean in a little, so they do not flicker against the front of a wall that meets them at a corner.
    for s in (-1, 1):
        p.taper([(s*a, 0, z) for a, z in ((1.25, 0), (1.5, 0), (1.5, FLOOR), (1.25, FLOOR))],
                [(s*a, THICK, z) for a, z in ((1.25, 0), (1.49, 0), (1.49, FLOOR), (1.25, FLOOR))], 'paving')
    p.box((-1.25, 1.25), (0, THICK), (2.75, FLOOR), 'paving')
    p.rod((.9, -.06, 0), (.9, -.06, FLOOR), .05, 'tile', 10)
    for z in (.5, 1.5, 2.5):
        p.box((.83, .97), (-.07, .02), (z-.015, z+.015), 'steel')
    p.box((-.95, -.65), (-.06, .02), (1.9, 2.1), 'steel')
    for z in (2.35, 2.4, 2.46):
        p.rod((-1.5, -.03, z), (1.5, -.03, z), .01, 'plastic', 5)


def slab(p, ring):
    """A floor or roof. The sides lean in, so they do not flicker against the wall around them."""
    p.taper([(x, y, 0) for x, y in ring], [(x*.99, y*.99, -.2) for x, y in ring], 'paving')


def roof(p):
    slab(p, [(-M/2, -M/2), (M/2, -M/2), (M/2, M/2), (-M/2, M/2)])


def roof_corner(p):
    """The roof, and the floor, of a round corner."""
    arc = [radians(-90+90*k/12) for k in range(13)]
    slab(p, [(-M/2, M/2), *[(-M/2+(M-.02)*cos(t), M/2+(M-.02)*sin(t)) for t in arc]])


def parapet(p):
    p.wall(height=1.05)
    p.box((-M/2, M/2), (-.03, THICK+.03), (1.05, 1.1), 'base')


def parapet_corner(p):
    """The middle is a step higher, as on many old corner buildings."""
    p.bend((M-THICK, M), (0, 1.05), 'wall')
    p.bend((M-THICK-.03, M+.03), (1.05, 1.1), 'base')
    p.bend((M-THICK, M), (1.1, 1.45), 'wall', 22.5, 67.5, 6)
    p.bend((M-THICK-.03, M+.03), (1.45, 1.5), 'base', 22.5, 67.5, 6)


def rebar_column(p):
    p.box((-.125, .125), (-.125, .125), (0, .35), 'paving')
    lean = [(.03, .02, 1.49), (-.04, .03, 1.35), (.02, -.05, 1.45), (-.02, -.02, 1.2)]
    for (sx, sy), (dx, dy, top) in zip(((-1, -1), (1, -1), (1, 1), (-1, 1)), lean):
        x, y = sx*.085, sy*.085
        p.rod((x, y, .3), (x, y, .9), .00635, 'steel', 6)
        p.rod((x, y, .9), (x+dx, y+dy, top), .00635, 'steel', 6)
    for z in (.5, .7, .88):
        c = [(-.095, -.095), (.095, -.095), (.095, .095), (-.095, .095)]
        for a, b in zip(c, c[1:]+c[:1]):
            p.rod((*a, z), (*b, z), .003, 'steel', 4)


def water_tank(p):
    """1,100 litres: 1.10 m wide and 1.44 m high, on a 1.5 m stand."""
    for x in (-.55, .55):
        for y in (-.55, .55):
            p.box((x-.1, x+.1), (y-.1, y+.1), (0, 1.38), 'brick')
    p.box((-.68, .68), (-.68, .68), (1.38, 1.5), 'paving')
    ribs = [(r, 1.5+z) for k in range(5) for r, z in ((.55, k*.2), (.55, k*.2+.14), (.53, k*.2+.16), (.53, k*.2+.18))]
    p.lathe([*ribs, (.55, 2.5), (.55, 2.55), (.26, 2.82), (.26, 2.88), (.28, 2.88), (.28, 2.94)], 'plastic')
    p.rod((.6, 0, 0), (.6, 0, 2.6), .02, 'tile', 8)
    p.rod((.6, 0, 2.6), (.48, 0, 2.6), .02, 'tile', 8)


def market_stall(p):
    """Thin posts on the grid, a sagging tarp and a table."""
    x, y = 1.45, .95
    top = lambda sx, sy: (sx*x, sy*y, 2.4 if sy < 0 else 2.55)
    for sx in (-1, 1):
        for sy in (-1, 1):
            p.rod((sx*x, sy*y, 0), top(sx, sy), .018, 'steel', 8)
        p.rod(top(sx, -1), top(sx, 1), .015, 'steel', 8)
    for sy in (-1, 1):
        p.rod(top(-1, sy), top(1, sy), .015, 'steel', 8)
    n = 8

    def tarp(i, j, under):
        u, v = i/n*2-1, j/n*2-1
        sag = .22*(1-u*u)*(1-v*v)
        return u*1.5, v*1.0, 2.43+.075*(v+1)-sag-under
    points = [tarp(i, j, h) for h in (0, .01) for j in range(n+1) for i in range(n+1)]
    at, s = lambda i, j: j*(n+1)+i, (n+1)**2
    faces = [(at(i, j), at(i+1, j), at(i+1, j+1), at(i, j+1)) for j in range(n) for i in range(n)]
    under = [tuple(s+k for k in reversed(f)) for f in faces]
    rim = [at(i, 0) for i in range(n)]+[at(n, j) for j in range(n)]+[at(i, n) for i in range(n, 0, -1)]+[at(0, j) for j in range(n, 0, -1)]
    p.solid(points, faces+under+[(a, a+s, b+s, b) for a, b in zip(rim, rim[1:]+rim[:1])], 'tarp')
    p.box((-1.3, 1.3), (-.75, .05), (.8, .84), 'paving')
    p.box((-1.28, 1.28), (-.76, -.74), (.3, .8), 'tarp')
    for sx in (-1, 1):
        for sy in (-.7, 0):
            p.box((sx*1.2-.03, sx*1.2+.03), (sy-.03, sy+.03), (0, .8), 'steel')


def market_counter(p):
    p.box((-M/2, M/2), (-.35, .4), (0, .1), 'base')
    p.box((-M/2, M/2), (-.4, .4), (.1, .95), 'tile')
    p.box((-M/2, M/2), (-.42, .4), (.95, 1.0), 'steel')


def market_roof(p):
    """One bay: 6 m wide and 3 m deep, 4.5 m clear below. Half a truss stands at each end, so bays join."""
    for y in (-M/2, M/2):
        inside = -.03 if y > 0 else .03
        y += inside
        for s in (-1, 1):
            p.box((s*2.93-.07, s*2.93+.07), (y-.03, y+.03), (0, 4.5), 'steel')
        p.rod((-M+.05, y, 4.55), (M-.05, y, 4.55), .03, 'steel', 6)
        for s in (-1, 1):
            p.rod((s*2.95, y, 4.75), (0, y, 5.5), .03, 'steel', 6)
        p.rod((-2.95, y, 4.5), (-2.95, y, 4.78), .03, 'steel', 6)
        p.rod((2.95, y, 4.5), (2.95, y, 4.78), .03, 'steel', 6)
        height = lambda x: 5.5-.75*abs(x)/2.95
        web = [(-2.95, 4.55), *[(x, 4.55 if k % 2 else height(x)) for k, x in enumerate((-2.2, -1.45, -.7, 0, .7, 1.45, 2.2))], (2.95, 4.55)]
        for a, b in zip(web, web[1:]):
            p.rod((a[0], y, a[1]), (b[0], y, b[1]), .015, 'steel', 5)
    for s in (-1, 1):
        waves = 36
        for k in range(8):
            a, b = k*M/8, (k+1)*M/8
            z = lambda x: 5.56-.75*x/2.95
            clear = k in (2, 3)
            ring = [(-M/2+M*i/waves, .018*(-1)**i) for i in range(waves+1)]
            up = [(s*x, y, z(x)+h+t) for x in (a, b) for t in (.008, 0) for y, h in ring]
            n = waves+1
            faces = []
            for i in range(waves):
                faces += [(i, i+1, 2*n+i+1, 2*n+i), (n+i, 3*n+i, 3*n+i+1, n+i+1), (i, n+i, n+i+1, i+1), (2*n+i, 2*n+i+1, 3*n+i+1, 3*n+i)]
            faces += [(0, 2*n, 3*n, n), (n-1, 2*n-1, 4*n-1, 3*n-1)]
            p.solid(up, faces, 'glow' if clear else 'tarp')


def sign(p):
    """An empty light box that stands out from the wall, on two brackets."""
    for z in (.5, 2.5):
        p.box((-.02, .02), (-.95, 0), (z-.02, z+.02), 'steel')
        p.box((-.08, .08), (-.02, 0), (z-.1, z+.1), 'steel')
    p.box((-.09, .09), (-.95, -.15), (0, FLOOR), 'steel')
    for s in (-1, 1):
        p.box(sorted((s*.09, s*.1)), (-.91, -.19), (.04, FLOOR-.04), 'glow')


# name: how to make it, and the box it must keep inside (Blender axes). A wall touches both sides exactly.
WALL = ((-1.5, 1.5), (-.12, .2), (0, 3))
TILE = ((-1.5, 1.5), (-1.5, 1.5), (-.1, .16))
ROAD = ((-3, 3), (-3, 3), (-.1, .01))
ROUND = ((-1.5, 1.6), (-1.6, 1.5), (0, 3))
PIECES = [
    ('road-straight', road_straight, ROAD), ('road-crossing', road_crossing, ROAD), ('road-junction', road_junction, ROAD),
    ('sidewalk', sidewalk, TILE), ('sidewalk-corner', sidewalk_corner, TILE), ('plaza-energy', plaza_energy, TILE),
    ('shop-open', shop_open, ((-1.5, 1.5), (-.12, .8), (0, 3))), ('shop-shutter', shop_shutter, WALL), ('shop-grille', shop_grille, WALL),
    ('street-door', street_door, ((-1.5, 1.5), (-.3, .2), (0, 3))), ('corner-ground', corner_ground, ROUND),
    ('wall-window', wall_window, WALL), ('wall-balcony', wall_balcony, ((-1.5, 1.5), (-.95, .2), (0, 3))), ('wall-side', wall_side, WALL),
    ('corner-upper', corner_upper, ROUND), ('roof', roof, ((-1.5, 1.5), (-1.5, 1.5), (-.2, 0))),
    ('parapet', parapet, ((-1.5, 1.5), (-.03, .23), (0, 1.1))), ('parapet-corner', parapet_corner, ((-1.5, 1.6), (-1.6, 1.5), (0, 1.5))),
    ('rebar-column', rebar_column, ((-.2, .2), (-.2, .2), (0, 1.5))), ('water-tank', water_tank, ((-.7, .7), (-.7, .7), (0, 2.95))),
    ('market-stall', market_stall, ((-1.5, 1.5), (-1, 1), (0, 2.6))), ('market-counter', market_counter, ((-1.5, 1.5), (-.42, .4), (0, 1))),
    ('market-roof', market_roof, ((-3, 3), (-1.5, 1.5), (0, 5.6))), ('sign', sign, ((-.1, .1), (-.95, 0), (0, 3))),
    ('roof-corner', roof_corner, ((-1.5, 1.5), (-1.5, 1.5), (-.2, 0))),
]
# These do not have to reach the sides of their box.
LOOSE = {'rebar-column', 'water-tank', 'sign', 'roof-corner'}


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    materials = {}
    for kind, grey in GREYS.items():
        m = materials[kind] = bpy.data.materials.new(f'grey_{kind}')
        if not m.use_nodes:
            m.use_nodes = True
        shader = m.node_tree.nodes['Principled BSDF']
        shader.inputs['Base Color'].default_value = (grey**2.2,)*3+(1,)
        shader.inputs['Roughness'].default_value = .85
    table, problems = [], []
    for number, (name, make, box) in enumerate(PIECES, 1):
        p = Piece()
        make(p)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(p.points, [], p.faces)
        used = sorted(set(p.kinds))
        for kind in used:
            mesh.materials.append(materials[kind])
        for face, kind in zip(mesh.polygons, p.kinds):
            face.material_index = used.index(kind)
        if mesh.validate():
            problems.append(f'{name}: has broken faces')
        import bmesh
        b = bmesh.new()
        b.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(b, faces=b.faces)
        open_edges = sum(not e.is_manifold for e in b.edges)
        b.to_mesh(mesh)
        b.free()
        if open_edges:
            problems.append(f'{name}: {open_edges} open edges')
        low, high = ([f(q[i] for q in p.points) for i in range(3)] for f in (min, max))
        for i, axis in enumerate('xyz'):
            if low[i] < box[i][0]-1e-5 or high[i] > box[i][1]+1e-5:
                problems.append(f'{name}: {axis} is {low[i]:.3f} to {high[i]:.3f}, allowed {box[i]}')
        if name not in LOOSE and (abs(low[0]-box[0][0]) > 1e-5 or high[0] < (1.5 if 'corner' in name else box[0][1])-1e-5):
            problems.append(f'{name}: does not reach its neighbours, x is {low[0]:.3f} to {high[0]:.3f}')
        mesh.calc_loop_triangles()
        ob = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(ob)
        bpy.ops.object.select_all(action='DESELECT')
        ob.select_set(True)
        bpy.ops.export_scene.gltf(filepath=str(out/f'{number:02}-{name}.glb'), use_selection=True, export_yup=True)
        table.append(dict(number=number, name=name, triangles=len(mesh.loop_triangles), size=[round(b-a, 3) for a, b in zip(low, high)]))
    (out/'pieces.json').write_text(json.dumps(table, indent=1)+'\n')
    for row in table:
        print(row['number'], row['name'], row['triangles'], 'triangles', row['size'])
    print('\n'.join(problems) or 'All pieces fit the grid.')
    return bool(problems)


if __name__ == '__main__':
    sys.exit(main(Path(sys.argv[1])))
