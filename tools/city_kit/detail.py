"""The street kit with colour, wear and detail, and two simpler versions of each piece for a distance.

Needs bpy, scipy and pillow. From the repository root:
    python tools/city_kit/detail.py target/city_kit_detail [--paint rose] [--levels 3] [NAME...]

`--paint` takes another set of wall colours from surface.py.

Axes and origins are those of blockout.py.
"""
import argparse
import json
from math import cos, pi, radians, sin
from pathlib import Path
import struct
import sys
import time

import bpy  # first, because it brings bmesh
import bmesh
import numpy as np
from PIL import Image
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blockout  # noqa: E402
from blockout import CURB, FLOOR, M, THICK, Piece  # noqa: E402
import surface  # noqa: E402

KINDS = list(surface.KINDS)
SHARP = {'wall', 'trim', 'paving', 'curb', 'raw', 'brick', 'glazed', 'pavers'}
TEXTURE = 2048
ARC = 6.0  # The 4.71 m of a round corner carry two repeats of the pattern.


class Shape(Piece):
    level = 0  # 0 is the full piece. 1 and 2 are for a distance.

    def rod(self, a, b, r, kind, sides=8):
        if self.level < 2 or r > .011:
            super().rod(a, b, r, kind, max(3, sides//2**self.level))

    def lathe(self, outline, kind, sides=24):
        super().lathe(outline, kind, max(6, sides//2**self.level))

    def borrow(self, make, **kinds):
        """Take a shape from the blockout, with other materials."""
        first = len(self.faces)
        make(self)
        self.kinds[first:] = [kinds[k] for k in self.kinds[first:]]

    def __init__(self, **notes):
        super().__init__()
        self.notes, self.hidden = notes, set()

    def grid(self, xs, ys, zs, full, kind, place=lambda x, y, z: (x, y, z), back=None, ground=False):
        """One closed skin around the cells of a grid for which full(x, y, z) is true. `place` can bend it.

        `back` is the material of the far side, if people see it. Of a `ground` piece they see the top.
        """
        cells = [[(a+b)/2 for a, b in zip(c, c[1:])] for c in (xs, ys, zs)]
        on = np.zeros([len(c)+2 for c in cells], bool)
        for i, x in enumerate(cells[0]):
            for j, y in enumerate(cells[1]):
                for k, z in enumerate(cells[2]):
                    on[i+1, j+1, k+1] = full(x, y, z)
        first, known = len(self.points), {}

        def point(i, j, k):
            if (i, j, k) not in known:
                known[i, j, k] = first+len(known)
                self.points.append(place(xs[i], ys[j], zs[k]))
            return known[i, j, k]
        for i, j, k in np.argwhere(on):
            for axis in range(3):
                for side in (0, 1):
                    near = [i, j, k]
                    near[axis] += 2*side-1
                    if on[tuple(near)]:
                        continue
                    corner = [i-1, j-1, k-1]
                    corner[axis] += side
                    u, v = [(1, 2), (2, 0), (0, 1)][axis]
                    ring = []
                    for du, dv in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        c = list(corner)
                        c[u] += du
                        c[v] += dv
                        ring.append(point(*c))
                    # The back, the ends and the top and bottom of a module are seldom seen, so they get fewer texels.
                    outer = corner[axis] in (0, len((xs, ys, zs)[axis])-1)
                    far = axis == 1 and side == 1
                    if outer and (far or axis == 0 or axis == 2 and not (side and ground)) and not (far and back):
                        self.hidden.add(len(self.faces))
                    self.faces.append(ring if side else ring[::-1])
                    self.kinds.append(back if far and outer and back else kind)


def spaced(a, b, step, *also):
    n = max(1, round((b-a)/step/2**Shape.level))
    return sorted({round(a+(b-a)*i/n, 5) for i in range(n+1)}.union(round(x, 5) for x in also))


def wall(p, hole):
    a, b, c, d = hole
    p.grid([-M/2, a, b, M/2], [0, THICK], sorted({0, c, d, FLOOR}), lambda x, y, z: not (a < x < b and c < z < d), 'wall')


def bent(x, y, z):
    """x is the angle in degrees, y the depth into the wall."""
    t = radians(x-90)
    return -M/2+(M-y)*cos(t), M/2+(M-y)*sin(t), z


def bar(p, x, y, z, kind, place=None, **more):
    p.grid(list(x), list(y), list(z), lambda *_: True, kind, place or (lambda *q: q), **more)


def padlock(p, x, z):
    p.box((x-.05, x+.05), (.0, .03), (z+.045, z+.075), 'iron')
    p.box((x-.028, x+.028), (-.012, .014), (z-.055, z), 'iron')
    ring = [(x+.019*cos(t), .001, z+.032*sin(t)) for t in np.linspace(0, pi, 7)]
    for a, b in zip(ring, ring[1:]):
        p.rod(a, b, .0045, 'iron', 6)


def shop_shutter():
    hole = (-1.2, 1.2, 0, 2.4)
    p = Shape(ground=True, ledges=[(-1.5, 1.5, 3.0, .22)], corners=[(-1.2, 2.4), (1.2, 2.4)])
    wall(p, hole)
    for s in (-1, 1):
        x = sorted((s*1.135, s*1.2))
        p.box(x, (.03, .04), (0, 2.4), 'shutter')
        p.box(x, (.095, .105), (0, 2.4), 'shutter')
        p.box(sorted((s*1.19, s*1.2)), (.04, .095), (0, 2.4), 'shutter')
    # Curved slats that hook into each other.
    profile = [(.072, 0), (.058, .006), (.046, .022), (.042, .04), (.046, .058), (.058, .074), (.072, .08)][::(1, 2, 3)[p.level]]
    points, n = [], 28
    for i in range(n):
        points += [(y, .1+i*.082+z) for y, z in profile]
    cols = np.linspace(-1.185, 1.185, (5, 3, 2)[p.level])
    first = len(p.points)
    front = [(x, y, z) for x in cols for y, z in points]
    p.points += front+[(x, .082, z) for x, y, z in front]
    m, half = len(points), len(front)
    at = lambda c, r, back=0: first+c*m+r+back*half
    for c in range(len(cols)-1):
        for r in range(m-1):
            p.faces.append((at(c, r), at(c+1, r), at(c+1, r+1), at(c, r+1)))
            p.faces.append((at(c, r, 1), at(c, r+1, 1), at(c+1, r+1, 1), at(c+1, r, 1)))
            p.hidden.add(len(p.faces)-1)
            p.kinds += ['shutter']*2
        for r, flip in ((0, False), (m-1, True)):
            f = (at(c, r), at(c, r, 1), at(c+1, r, 1), at(c+1, r))
            p.faces.append(f[::-1] if flip else f)
            p.kinds.append('shutter')
    for c, flip in ((0, True), (len(cols)-1, False)):
        for r in range(m-1):
            f = (at(c, r), at(c, r, 1), at(c, r+1, 1), at(c, r+1))
            p.faces.append(f if flip else f[::-1])
            p.hidden.add(len(p.faces)-1)
            p.kinds.append('shutter')
    p.box((-1.185, 1.185), (.035, .09), (.01, .1), 'shutter')
    p.box((-1.185, 1.185), (.02, .035), (.01, .03), 'iron')
    for s in (-1, 1):
        padlock(p, s*1.06, .07)
    p.rod((-.09, .0, .065), (.09, .0, .065), .007, 'iron', 8)
    for x in (-.09, .09):
        p.rod((x, .0, .065), (x, .036, .065), .007, 'iron', 8)
    bar(p, (-1.2, 1.2), (.0, .2), (-.0, .012), 'trim')
    return p


def panes(p, x0, x1, z0, z1, uprights):
    p.box((x0, x1), (.095, .105), (z0, z1), 'glass')
    w = .022
    for x in (x0+w, *uprights, x1-w):
        p.box((x-w, x+w), (.075, .125), (z0, z1), 'frame')
    for z in (z0+w, z1-w):
        p.box((x0, x1), (.078, .122), (z-w, z+w), 'frame')


def wall_balcony():
    hole = (-.45, .45, .15, 2.25)
    r, out, w = .6, .9, 1.35
    p = Shape(ledges=[(-.52, .52, 2.25, .1), (-1.35, 1.35, .95, .7), (-1.5, 1.5, 3.0, .15)], corners=[(-.45, 2.25), (.45, 2.25)])
    wall(p, hole)
    panes(p, *hole, (0,))
    p.box((-.45, .45), (.078, .122), (1.0, 1.04), 'frame')

    def outline(inset):
        e, s, t = r-inset, w-inset, out-inset
        right = [(s-e+e*sin(radians(a)), -t+e-e*cos(radians(a))) for a in range(0, 91, (9, 18, 45)[p.level])]
        mid = [(-(s-e)+2*(s-e)*i/4, -t) for i in range(1, 4)]
        return [(-s, 0), *[(-x, y) for x, y in reversed(right)], *mid, *right, (s, 0)]

    def ring(outer, inner, z, kind):
        """A strip that follows the front, open at the wall."""
        n = len(outer)
        points = [(*q, h) for h in z for line in (outer, inner) for q in line]
        a, b, c, d = 0, n, 2*n, 3*n
        faces = [(a, b, d, c), (n-1, c+n-1, d+n-1, b+n-1)]
        for i in range(n-1):
            faces += [(a+i, a+i+1, c+i+1, c+i), (b+i, d+i, d+i+1, b+i+1), (c+i, c+i+1, d+i+1, d+i), (a+i, b+i, b+i+1, a+i+1)]
        p.solid(points, faces, kind)
    p.prism([(x, y) for x, y in outline(-.03)], (0, .15), 'trim')
    ring(outline(0), outline(.1), (.15, .9), 'wall')
    ring(outline(-.02), outline(.12), (.9, .95), 'trim')
    rail = outline(.05)
    for h, size in ((1.15, .02), (1.06, .009)):
        for a, b in zip(rail, rail[1:]):
            p.rod((*a, h), (*b, h), size, 'iron', 8)
    for i in range(0, len(rail), (4, 3, 3)[p.level]):
        p.rod((*rail[i], .94), (*rail[i], 1.15), .011, 'iron', 6)
    # The drain that leaves the stain on the front of every balcony.
    p.rod((.8, -.84, .17), (.8, -.99, .155), .022, 'iron', 10)
    return p


def corner(openings, **notes):
    deg = lambda d: d/90*ARC
    p = Shape(round=True, corners=[(deg(x), z) for a, b, c, d in openings for x in (a, b) for z in (c, d) if z > 0], **notes)
    a, b, c, d = openings[0]
    p.grid(spaced(0, 90, 3.75, a, b), [0, THICK], sorted({0, c, d, FLOOR}), lambda x, y, z: not (a < x < b and c < z < d), 'wall', bent)
    return p


def corner_ground():
    hole = (33.75, 56.25, 0, 2.3)
    p = corner([hole], ground=True, ledges=[(0, ARC, 3.0, .4)])
    a, b, c, d = hole
    # A folding door of sheet steel in four leaves, with a small grille in two of them.
    bar(p, spaced(a, b, 5.625), (.125, .135), (0, d), 'iron', bent)
    for i in range(4):
        x0, x1 = a+(b-a)*i/4+.12, a+(b-a)*(i+1)/4-.12
        bar(p, (x0, x1), (.1, .12), (.03, d), 'shutter', bent)
        for x in ((x0, x0+.8), (x1-.8, x1)):
            bar(p, x, (.085, .1), (.03, d), 'shutter', bent)
        for z in ((.03, .1), (1.02, 1.09), (d-.07, d)):
            bar(p, (x0+.8, x1-.8), (.085, .1), z, 'shutter', bent)
        if i in (1, 2):
            for k in range(6):
                x = x0+1.3+(x1-x0-2.6)*k/5
                p.rod(bent(x, .09, 1.45), bent(x, .09, 1.95), .006, 'iron', 6)
            for z in (1.45, 1.95):
                p.rod(bent(x0+1, .09, z), bent(x1-1, .09, z), .008, 'iron', 6)
    x = (a+b)/2
    p.rod(bent(x-1.2, .07, 1.15), bent(x+1.2, .07, 1.15), .011, 'iron', 8)
    bar(p, spaced(a-1, b+1, 3.75), (-.05, .2), (0, .03), 'trim', bent)
    return p


def corner_upper():
    a, b, c, d = hole = (22.5, 67.5, .95, 2.25)
    deg = lambda x: x/90*ARC
    eyebrow = (deg(15), deg(75))
    p = corner([hole], ledges=[(*eyebrow, .87, .75), (0, ARC, 3.0, .3)])
    n = 6
    edges = [a+(b-a)*i/n for i in range(n+1)]
    for x0, x1 in zip(edges, edges[1:]):
        bar(p, (x0, x1), (.095, .105), (c, d), 'glass', bent)
        for z in ((c, c+.045), (d-.045, d), (c+.9, c+.94)):
            bar(p, (x0, x1), (.078, .122), z, 'frame', bent)
    for x in edges:
        bar(p, (max(a, x-.45), min(b, x+.45)), (.072, .125), (c, d), 'frame', bent)
    arc = spaced(0, 90, 3.75)
    bar(p, arc, (-.08, 0), (0, .12), 'trim', bent)
    for z in ((.87, .95), (2.25, 2.33)):
        bar(p, spaced(15, 75, 3.75), (-.07, 0), z, 'trim', bent)
    return p


def sidewalk():
    p = Shape()
    bar(p, (-M/2, M/2), (-M/2+.15, M/2), (0, CURB), 'paving', ground=True)
    bar(p, (-M/2, M/2), (-M/2, -M/2+.15), (-.1, CURB), 'curb', ground=True)
    return p


def sidewalk_corner():
    """The ramp is 1.25 m long and falls 0.15 m, which is 12 %."""
    p = Shape(round={'curb', 'ramp'})
    a, b = 36, 54
    bar(p, (-M/2, M/2), (-M/2, M/2), (-.1, 0), 'asphalt', ground=True)
    for c, d in ((0, a), (b, 90)):
        bar(p, spaced(c, d, 4.5), (0, .15), (0, CURB), 'curb', bent, ground=True)
        bar(p, spaced(c, d, 4.5), (.15, 1.25, M-.01), (0, CURB), 'paving', bent, ground=True)
    bar(p, spaced(a, b, 4.5), (1.25, M-.01), (0, CURB), 'paving', bent, ground=True)
    bar(p, spaced(a, b, 4.5), (0, 1.25), (0, 1), 'ramp', lambda x, y, z: bent(x, y, z*(.004+(CURB-.004)*y/1.25)), ground=True)
    return p


def road(**notes):
    p = Shape(**notes)
    bar(p, (-M, M), (-M, M), (-.1, 0), 'asphalt', ground=True)
    return p


def road_straight():
    return road(lanes=(-1.5, 1.5), dusty=True, paint=[(-1, 1, -.06, .06), (-M-1, M+1, 2.85, 2.95), (-M-1, M+1, -2.95, -2.85)], repairs=[(-2.3, -1.2, .5, 2.2), (1.3, 2.5, -2.3, -1.7)])


def road_crossing():
    return road(lanes=(-1.5, 1.5), dusty=True, paint=[(-1.5+.03*(-1)**i, 1.5-.02*(-1)**i, -2.75+i, -2.25+i) for i in range(6)], repairs=[(1.9, 2.7, .2, 1.3)])


def road_junction():
    p = road(repairs=[(-1.9, -.6, -2.2, -1.2), (.9, 1.5, .4, 2.6)])
    p.lathe([(.46, 0), (.46, .004)], 'raw', 32)
    p.lathe([(.33, .004), (.33, .009), (.30, .011)], 'iron', 32)
    for i in range(6):
        t = pi*i/6
        p.rod((-.24*cos(t), -.24*sin(t), .011), (.24*cos(t), .24*sin(t), .011), .008, 'iron', 4)
    return p


def plaza_energy():
    p = Shape()
    top = CURB-.01
    bar(p, (-M/2, M/2), (-M/2, M/2), (0, top), 'pavers', ground=True)
    for s in (-1, 1):
        bar(p, sorted((s*1.04, s*1.2)), (-1.2, 1.2), (top-.01, CURB), 'raw', ground=True)
        bar(p, (-1.04, 1.04), sorted((s*1.04, s*1.2)), (top-.01, CURB), 'raw', ground=True)
        p.box(sorted((s*.97, s*1.04)), (-1.04, 1.04), (top-.01, CURB+.002), 'iron')
        p.box((-.97, .97), sorted((s*.97, s*1.04)), (top-.01, CURB+.002), 'iron')
    side, g = .48, .012
    for i in range(4):
        for j in range(4):
            x, y = -.96+i*side, -.96+j*side
            p.prism([(x+g, y+g), (x+side-2*g, y+g), (x+g, y+side-2*g)], (top-.01, CURB-.002), 'energy')
            p.prism([(x+side-g, y+2*g), (x+side-g, y+side-g), (x+2*g, y+side-g)], (top-.01, CURB-.002), 'energy')
    return p


def crate(p, x, y, z, what, wide=.5, deep=.34, high=.24):
    """A slatted crate with fruit in it."""
    t = .012
    for s in (-1, 1):
        for k in range(3):
            h = (z+.01+k*.078, z+.07+k*.078)
            p.box((x-wide/2, x+wide/2), sorted((y+s*deep/2, y+s*(deep/2-t))), h, 'wood')
            p.box(sorted((x+s*wide/2, x+s*(wide/2-t))), (y-deep/2+t, y+deep/2-t), h, 'wood')
        for e in (-1, 1):
            p.box(sorted((x+s*(wide/2-t), x+s*(wide/2-t-.03))), sorted((y+e*(deep/2-t), y+e*(deep/2-t-.03))), (z, z+high), 'wood')
    p.box((x-wide/2+t, x+wide/2-t), (y-deep/2+t, y+deep/2-t), (z, z+.02), 'wood')
    if not what:
        return
    p.box((x-wide/2+t, x+wide/2-t), (y-deep/2+t, y+deep/2-t), (z+.02, z+high-.06), what)
    if p.level == 2:
        return
    r = .046
    for i in range(5):
        for j in range(3):
            cx, cy, cz = x-.19+i*.095, y-.1+j*.1, z+high-.05+.012*((i*7+j*5) % 3)
            n = 8 if p.level == 0 else 5
            rings = [(r*.55, -.6*r), (r, 0), (r*.8, .6*r), (r*.3, .95*r)]
            points = [(cx+q*cos(2*pi*k/n), cy+q*sin(2*pi*k/n), cz+h) for q, h in rings for k in range(n)]
            faces = [(a*n+k, a*n+(k+1) % n, (a+1)*n+(k+1) % n, (a+1)*n+k) for a in range(3) for k in range(n)]
            p.solid(points, [tuple(reversed(range(n))), *faces, tuple(range(3*n, 4*n))], what)


def shop_open():
    hole = (-1.2, 1.2, 0, 2.4)
    p = Shape(ground=True, ledges=[(-1.5, 1.5, 3.0, .22)], corners=[(-1.2, 2.4), (1.2, 2.4)])
    wall(p, hole)
    for s in (-1, 1):
        x = sorted((s*1.135, s*1.2))
        p.box(x, (.03, .04), (0, 2.4), 'shutter')
        p.box(x, (.095, .105), (0, 2.4), 'shutter')
    # The shutter is a roll behind the lintel. Its last slats and the bottom bar hang in the opening.
    p.rod((-1.2, .39, 2.56), (1.2, .39, 2.56), .17, 'shutter', 20)
    for i in range(2):
        p.box((-1.17, 1.17), (.05, .07), (2.28+i*.06, 2.34+i*.06), 'shutter')
    p.box((-1.185, 1.185), (.035, .09), (2.2, 2.28), 'shutter')
    bar(p, (-1.2, 1.2), (0, .2), (0, .012), 'trim')
    # A glass counter on a tiled foot, and crates next to it.
    p.box((-1.12, .1), (.26, .74), (0, .35), 'glazed')
    p.box((-1.1, .08), (.28, .72), (.35, .93), 'glass')
    for x in (-1.11, .09):
        for y in (.27, .73):
            p.box((x-.012, x+.012), (y-.012, y+.012), (.35, .93), 'steel')
    p.box((-1.13, .11), (.25, .75), (.93, .965), 'steel')
    crate(p, .62, .45, 0, None)
    crate(p, .62, .45, .25, 'orange')
    crate(p, -.2, .5, .965, 'green', .5, .34, .2)
    # Papayas in nets, on hooks under the lintel.
    for i, x in enumerate((-.8, -.45, -.1, .3, .7)):
        p.rod((x, .16, 2.4), (x, .16, 2.12), .004, 'iron', 4)
        h = 2.12-.02*(i % 3)
        ring = [(.03, 0), (.075, -.08), (.085, -.2), (.05, -.27)]
        n = (8, 5, 4)[p.level]
        points = [(x+q*cos(2*pi*k/n), .16+.7*q*sin(2*pi*k/n), h+z) for q, z in reversed(ring) for k in range(n)]
        p.solid(points, [tuple(reversed(range(n))), *[(a*n+k, a*n+(k+1) % n, (a+1)*n+(k+1) % n, (a+1)*n+k) for a in range(3) for k in range(n)], tuple(range(3*n, 4*n))], ('orange', 'green')[i % 2])
    return p


def shop_grille():
    a, b, c, d = hole = (-.75, .75, .9, 2.1)
    p = Shape(ground=True, ledges=[(-1.5, 1.5, 3.0, .22), (a-.05, b+.05, .84, .5)], corners=[(x, z) for x in (a, b) for z in (c, d)])
    wall(p, hole)
    panes(p, *hole, (0,))
    bar(p, (a-.07, b+.07), (-.14, .09), (c-.06, c), 'trim')
    y, gate = -.1, (-.15, .15, c+.02, c+.3)
    frame = [(a, c+.02), (b, c+.02), (b, d-.02), (a, d-.02)]
    for (x0, z0), (x1, z1) in zip(frame, frame[1:]+frame[:1]):
        p.rod((x0, y, z0), (x1, y, z1), .009, 'iron', 6)
    for (x0, x1, z0, z1) in (gate,):
        q = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
        for (u, v), (w, e) in zip(q, q[1:]+q[:1]):
            p.rod((u, y-.004, v), (w, y-.004, e), .007, 'iron', 6)
    # Diamonds of flat bar, cut where the hatch is.
    step = .15 if p.level == 0 else .3
    for lean in (-1, 1):
        k = a-1.2
        while k < b+1.2:
            inside = []
            for i in range(241):
                z = c+.02+(d-c-.04)*i/240
                x = k+(z-c)*.62 if lean > 0 else k+(d-z)*.62
                if a <= x <= b and not (gate[0] < x < gate[1] and z < gate[3]):
                    inside.append((x, z))
                elif inside:
                    break
            if len(inside) > 8:
                p.rod((inside[0][0], y+.003*lean, inside[0][1]), (inside[-1][0], y+.003*lean, inside[-1][1]), .006, 'iron', 4)
            k += step
    for x in (a, b):
        for z in (c+.15, d-.15):
            p.rod((x, y, z), (x, .005, z), .009, 'iron', 6)
    return p


def street_door():
    hole = (-.5, .5, 0, 2.7)
    p = Shape(ground=True, ledges=[(-1.5, 1.5, 3.0, .22), (.8, .985, 1.3, .35)], corners=[(-.5, 2.7), (.5, 2.7)])
    wall(p, hole)
    for s in (-1, 1):
        p.box(sorted((s*.44, s*.5)), (.05, .17), (.15, 2.7), 'door')
    for z in ((2.17, 2.25), (2.63, 2.7)):
        p.box((-.44, .44), (.05, .17), z, 'door')
    p.box((-.44, .44), (.11, .15), (.15, 2.17), 'door')
    p.box((-.006, .006), (.1, .11), (.15, 2.17), 'iron')
    for s in (-1, 1):
        for z0, z1 in ((.3, .85), (1.0, 1.25), (1.4, 2.05)):
            x0, x1 = sorted((s*.06, s*.39))
            for x, z in (((x0, x0+.025), (z0, z1)), ((x1-.025, x1), (z0, z1)), ((x0+.025, x1-.025), (z0, z0+.025)), ((x0+.025, x1-.025), (z1-.025, z1))):
                p.box(x, (.09, .11), z, 'door')
            p.box((x0+.07, x1-.07), (.098, .11), (z0+.07, z1-.07), 'door')
    p.box((-.44, .44), (.12, .13), (2.25, 2.63), 'glass')
    for i in range(8):
        x = -.385+i*.11
        p.rod((x, .08, 2.24), (x, .08, 2.64), .007, 'iron', 6)
    p.box((.02, .07), (.085, .11), (1.28, 1.36), 'iron')
    p.rod((.045, .05, 1.1), (.045, .11, 1.1), .02, 'iron', 10)
    bar(p, (-.65, .65), (-.3, .2), (0, .15), 'raw', ground=True)
    bar(p, (.8, .985), (-.085, 0), (1.3, 1.6), 'box')
    p.box((.83, .955), (-.09, -.085), (1.42, 1.55), 'glass')
    p.rod((.89, -.03, 1.6), (.89, -.03, 3.0), .0125, 'pvc', 8)
    p.box((.62, .67), (-.025, 0), (1.3, 1.39), 'box')
    return p


def wall_window():
    hole = (-.7, .7, .95, 2.15)
    p = Shape(ledges=[(-.8, .8, .87, .6), (-1.5, 1.5, 3.0, .15)], corners=[(x, z) for x in (-.7, .7) for z in (.95, 2.15)])
    wall(p, hole)
    panes(p, *hole, (-.02, .02))
    bar(p, (-.8, .8), (-.06, .075), (.87, .95), 'trim')
    return p


def wall_side():
    """Raw brick in a concrete frame. The ends lean in a little, so they do not flicker at a corner."""
    p = Shape()
    bar(p, (-1.25, 1.25), (.02, THICK), (0, 2.75), 'brick')
    lean = lambda x, y, z: (x*(1-.0333*y) if abs(x) > 1.4 else x, y, z)
    p.grid([-1.5, -1.25, 1.25, 1.5], [0, THICK], [0, 2.75, FLOOR], lambda x, y, z: abs(x) > 1.25 or z > 2.75, 'raw', lean)
    p.rod((.9, -.06, 0), (.9, -.06, FLOOR), .05, 'pvc', 14)
    p.rod((.9, -.06, 1.45), (.9, -.06, 1.58), .058, 'pvc', 14)
    for z in (.5, 1.3, 2.5):
        p.box((.83, .97), (-.07, .02), (z-.015, z+.015), 'iron')
    p.rod((-.3, .03, 2.45), (-.3, -.1, 2.45), .04, 'zinc', 12)
    bar(p, (-.95, -.75), (-.07, .03), (1.75, 2.05), 'box')
    p.rod((-.85, -.02, 2.05), (-.85, -.02, 2.6), .0125, 'pvc', 8)
    n = 10 if p.level == 0 else 4
    for k, (z, sag) in enumerate(((2.62, .05), (2.66, .1), (2.58, .16))):
        xs = [-1.5+3*i/n for i in range(n+1)]
        for x0, x1 in zip(xs, xs[1:]):
            h = [z-sag*(1-(x/1.5)**2) for x in (x0, x1)]
            p.rod((x0, -.035-.012*k, h[0]), (x1, -.035-.012*k, h[1]), .011, 'rubber', 6)
            # A rod across a slope would poke out of the module by a hair.
            p.points[-12:] = [(min(1.5, max(-1.5, a)), b, c) for a, b, c in p.points[-12:]]
    return p


def parapet():
    p = Shape(ledges=[(-1.5, 1.5, 1.05, .6)])
    p.grid([-M/2, M/2], [0, THICK], [0, 1.05], lambda *_: True, 'wall', back='brick')
    bar(p, (-M/2, M/2), (-.03, THICK+.03), (1.05, 1.1), 'trim', ground=True)
    return p


def parapet_corner():
    p = Shape(round=True, ledges=[(0, ARC, 1.05, .6), (ARC/4, ARC*3/4, 1.45, .5)])
    p.grid(spaced(0, 90, 3.75, 22.5, 67.5), [0, THICK], [0, 1.05, 1.45], lambda x, y, z: z < 1.05 or 22.5 < x < 67.5, 'wall', bent, back='brick')
    for c, d in ((0, 22.5), (67.5, 90)):
        bar(p, spaced(c, d, 3.75), (-.03, THICK+.03), (1.05, 1.1), 'trim', bent, ground=True)
    bar(p, spaced(21.9, 68.1, 3.85), (-.03, THICK+.03), (1.45, 1.5), 'trim', bent, ground=True)
    return p


def roof():
    p = Shape()
    p.borrow(blockout.roof, paving='screed')
    return p


def roof_corner():
    p = Shape()
    p.borrow(blockout.roof_corner, paving='screed')
    return p


def rebar_column():
    p = Shape()
    top = lambda x, y, z: (x, y, z+(.03*sin(x*90)+.025*sin(y*70+1) if z > .3 else 0))
    g = [-.125, -.05, .04, .125] if p.level == 0 else [-.125, .125]
    p.grid(g, g, [0, .33], lambda *_: True, 'raw', top, ground=True)
    lean = [(.03, .02, 1.49), (-.04, .03, 1.35), (.02, -.05, 1.45), (-.02, -.02, 1.2)]
    for (sx, sy), (dx, dy, high) in zip(((-1, -1), (1, -1), (1, 1), (-1, 1)), lean):
        x, y = sx*.085, sy*.085
        mid = (x+dx*.35, y+dy*.35, (.9+high)/2)
        for a, b in (((x, y, .28), (x, y, .9)), ((x, y, .9), mid), (mid, (x+dx, y+dy, high))):
            super(Shape, p).rod(a, b, .0065 if p.level < 2 else .009, 'rebar', (8, 4, 3)[p.level])
        if p.level == 0:
            for i in range(26):
                z = .36+i*.021
                p.rod((x, y, z), (x, y, z+.007), .0082, 'rebar', 6)
    for z in (.5, .7, .88):
        c = [(-.095, -.095), (.095, -.095), (.095, .095), (-.095, .095)]
        for a, b in zip(c, c[1:]+c[:1]):
            p.rod((*a, z), (*b, z), .0035, 'rebar', 5)
    return p


def water_tank():
    p = Shape()
    for x in (-.55, .55):
        for y in (-.55, .55):
            bar(p, (x-.12, x+.12), (y-.12, y+.12), (0, 1.38), 'brick', back='brick')
    bar(p, (-.68, .68), (-.68, .68), (1.38, 1.5), 'raw', back='raw', ground=True)
    ribs = [(r, 1.5+z) for k in range(5) for r, z in ((.55, k*.2), (.55, k*.2+.13), (.535, k*.2+.145), (.535, k*.2+.185))]
    if p.level == 2:
        ribs = [(.55, 1.5)]
    p.lathe([*ribs, (.55, 2.5), (.55, 2.55), (.50, 2.63), (.28, 2.80), (.26, 2.86), (.29, 2.86), (.29, 2.91), (.20, 2.94)], 'plastic', 40)
    p.rod((.62, 0, 0), (.62, 0, 2.62), .02, 'pvc', 10)
    p.rod((.62, 0, 2.6), (.46, 0, 2.6), .02, 'pvc', 10)
    p.rod((.2, -.5, 1.58), (.2, -.66, 1.58), .022, 'pvc', 10)
    p.rod((.2, -.645, 1.58), (.2, -.645, 0), .018, 'pvc', 10)
    p.rod((.2, -.61, 1.58), (.2, -.61, 1.65), .012, 'iron', 8)
    p.box((.15, .25), (-.62, -.6), (1.645, 1.66), 'orange')
    return p


def market_stall():
    p = Shape()
    x, y = 1.45, .95
    top = lambda sx, sy: (sx*x, sy*y, 2.4 if sy < 0 else 2.55)
    for sx in (-1, 1):
        for sy in (-1, 1):
            p.rod((sx*x, sy*y, 0), top(sx, sy), .018, 'post', 10)
            p.box((sx*x-.04, sx*x+.04), (sy*y-.04, sy*y+.04), (0, .008), 'post')
            a = top(sx, sy)
            p.rod((a[0], a[1], a[2]+.01), (a[0]-sx*.1, a[1]-sy*.02, a[2]-.22), .005, 'rope', 5)
        p.rod(top(sx, -1), top(sx, 1), .015, 'post', 8)
    for sy in (-1, 1):
        p.rod(top(-1, sy), top(1, sy), .015, 'post', 8)
    n = (12, 6, 3)[p.level]

    def sheet(i, j, under):
        u, v = i/n*2-1, j/n*2-1
        sag = .2*(1-u*u)*(1-v*v)*(1+.25*sin(u*5+v*3))
        return u*1.5, v*1.0, 2.43+.075*(v+1)-sag-under
    points = [sheet(i, j, h) for h in (0, .008) for j in range(n+1) for i in range(n+1)]
    at, s = lambda i, j: j*(n+1)+i, (n+1)**2
    faces = [(at(i, j), at(i+1, j), at(i+1, j+1), at(i, j+1)) for j in range(n) for i in range(n)]
    rim = [at(i, 0) for i in range(n)]+[at(n, j) for j in range(n)]+[at(i, n) for i in range(n, 0, -1)]+[at(0, j) for j in range(n, 0, -1)]
    p.solid(points, faces+[tuple(s+k for k in reversed(f)) for f in faces]+[(a, a+s, b+s, b) for a, b in zip(rim, rim[1:]+rim[:1])], 'tarp')
    # A hem that hangs from the front edge.
    m = (16, 8, 2)[p.level]
    edge = [(-1.5+3*i/m, -1.0+.0*i, 2.425, 2.25+.025*sin(i*1.7)) for i in range(m+1)]
    low = [(a, b+.012*sin(a*9), d) for a, b, c, d in edge]
    low = [(a, max(-1.0, b), d) for a, b, d in low]
    pts = [(a, b, c) for a, b, c, d in edge]+low
    pts += [(a, b+.006, c) for a, b, c in pts]
    k = m+1
    hem = []
    for i in range(m):
        hem += [(i, k+i, k+i+1, i+1), (2*k+i, 2*k+i+1, 3*k+i+1, 3*k+i), (i, i+1, 2*k+i+1, 2*k+i), (k+i, 3*k+i, 3*k+i+1, k+i+1)]
    p.solid(pts, hem+[(0, 2*k, 3*k, k), (m, k+m, 3*k+m, 2*k+m)], 'tarp')
    for i in range(4):
        p.box((-1.3, 1.3), (-.75+i*.2, -.56+i*.2), (.8, .83), 'wood')
    for sx in (-1, 1):
        for sy in (-.7, 0):
            p.box((sx*1.2-.03, sx*1.2+.03), (sy-.03, sy+.03), (0, .8), 'wood')
    p.box((-1.305, 1.305), (-.765, -.755), (.32, .835), 'cloth')
    p.box((-1.305, 1.305), (-.765, .055), (.83, .838), 'cloth')
    for x, what in ((-.95, 'orange'), (-.35, 'green'), (.3, 'orange')):
        crate(p, x, -.38, .838, what)
    crate(p, .95, -.1, 0, None)
    crate(p, .95, -.1, .25, 'green')
    return p


def market_counter():
    p = Shape()
    bar(p, (-M/2, M/2), (-.35, .4), (0, .1), 'raw', back='raw')
    bar(p, (-M/2, M/2), (-.4, .4), (.1, .95), 'glazed', back='glazed')
    p.box((-M/2, M/2), (-.42, .4), (.95, 1.0), 'steel')
    return p


def market_roof():
    p = Shape()
    for y in (-M/2+.03, M/2-.03):
        for s in (-1, 1):
            p.box((s*2.93-.07, s*2.93+.07), (y-.03, y+.03), (0, 4.5), 'truss')
            p.box((s*2.9-.1, s*2.9+.1), (y-.03, y+.03), (0, .012), 'truss')
            p.rod((s*2.95, y, 4.75), (0, y, 5.5), .03, 'truss', 8)
            p.rod((s*2.95, y, 4.5), (s*2.95, y, 4.78), .03, 'truss', 8)
        p.rod((-M+.05, y, 4.55), (M-.05, y, 4.55), .03, 'truss', 8)
        height = lambda x: 5.5-.75*abs(x)/2.95
        web = [(-2.95, 4.55), *[(x, 4.55 if k % 2 else height(x)) for k, x in enumerate((-2.2, -1.45, -.7, 0, .7, 1.45, 2.2))], (2.95, 4.55)]
        for a, b in zip(web, web[1:]):
            super(Shape, p).rod((a[0], y, a[1]), (b[0], y, b[1]), .015, 'truss', (6, 4, 3)[p.level])
    for s in (-1, 1):
        for x in (.5, 1.5, 2.5):
            z = 5.535-.75*x/2.95
            p.box((s*x-.025, s*x+.025), (-M/2, M/2), (z-.05, z), 'truss')
        waves = (72, 36, 2)[p.level]
        for k in range(4):
            a, b = k*M/4, (k+1)*M/4
            z = lambda x: 5.565-.75*x/2.95
            ring = [(-M/2+M*i/waves, .009*sin(2*pi*i/4) if p.level == 0 else .009*(-1)**i) for i in range(waves+1)]
            up = [(s*x, y, z(x)+h+t) for x in (a, b) for t in (.004, 0) for y, h in ring]
            n = waves+1
            faces = []
            for i in range(waves):
                faces += [(i, i+1, 2*n+i+1, 2*n+i), (n+i, 3*n+i, 3*n+i+1, n+i+1), (i, n+i, n+i+1, i+1), (2*n+i, 2*n+i+1, 3*n+i+1, 3*n+i)]
            faces += [(0, 2*n, 3*n, n), (n-1, 2*n-1, 4*n-1, 3*n-1)]
            p.solid(up, faces, 'clear' if k == 1 else 'zinc')
    return p


def sign():
    """A light box that says MERCADO."""
    p = Shape()
    for z in (.5, 2.5):
        p.box((-.02, .02), (-.15, -.02), (z-.02, z+.02), 'iron')
        p.box((-.08, .08), (-.02, 0), (z-.1, z+.1), 'iron')
        for x in (-.05, .05):
            p.rod((x, -.03, z+.06), (x, -.01, z+.06), .012, 'iron', 6)
    p.box((-.09, .09), (-.95, -.15), (0, FLOOR), 'box')
    for s in (-1, 1):
        p.box(sorted((s*.085, s*.093)), (-.91, -.19), (.04, FLOOR-.04), 'sign')
        for y in ((-.95, -.91), (-.19, -.15)):
            p.box(sorted((s*.09, s*.1)), y, (0, FLOOR), 'box')
        for z in ((0, .04), (FLOOR-.04, FLOOR)):
            p.box(sorted((s*.09, s*.1)), (-.91, -.19), z, 'box')
    path = [(0, -.15, 1.2), (0, -.09, 1.1), (0, -.03, 1.2), (0, -.01, 1.4)]
    for a, b in zip(path, path[1:]):
        p.rod(a, b, .008, 'rubber', 6)
    return p


def metro_track():
    """12 m of raised track on one pier, along X. The deck is 9 m above the street."""
    p = Shape()
    round_pier = [(.62*cos(t), .62*sin(t)) for t in np.linspace(0, 2*pi, (21, 13, 9)[p.level])[:-1]]
    p.prism(round_pier, (0, 6.6), 'raw')
    p.solid([(x, y, z) for z, w, d in ((6.6, .75, .75), (7.6, .9, 2.3), (7.8, .9, 2.3)) for x, y in ((-w, -d), (w, -d), (w, d), (-w, d))],
            [(3, 2, 1, 0), (8, 9, 10, 11), *[(a*4+k, a*4+(k+1) % 4, (a+1)*4+(k+1) % 4, (a+1)*4+k) for a in (0, 1) for k in range(4)]], 'raw')
    bar(p, spaced(-6, 6, 3), (-1.6, 1.6), (7.8, 8.7), 'raw', back='raw')
    bar(p, spaced(-6, 6, 3), (-2.4, 2.4), (8.7, 9.0), 'raw', back='raw', ground=True)
    for s in (-1, 1):
        bar(p, spaced(-6, 6, 3), sorted((s*2.25, s*2.4)), (9.0, 9.9), 'trim', back='trim', ground=True)
        p.box((-6, 6), sorted((s*.72, s*.79)), (9.0, 9.16), 'rebar')
    if p.level < 2:
        for i in range(16):
            x = -5.625+i*.75
            p.box((x-.12, x+.12), (-1.1, 1.1), (9.0, 9.05), 'raw')
    return p


def metro_train():
    """One car of 11.8 m. Its wheels stand on z = 0."""
    p = Shape()
    w, lo, hi, e = 1.35, .32, 3.45, .28
    side = [(-w, lo), (w, lo), (w, hi-e), (w-e*.35, hi-e*.3), (w-e, hi), (-w+e, hi), (-w+e*.35, hi-e*.3), (-w, hi-e)]
    ring = lambda x, k: [(x, y*k, lo+(z-lo)*(.5+.5*k)) for y, z in side]
    p.solid([q for x, k in ((-5.9, .86), (-5.55, 1), (5.55, 1), (5.9, .86)) for q in ring(x, k)],
            [tuple(reversed(range(8))), tuple(range(24, 32)), *[(a*8+k, a*8+(k+1) % 8, (a+1)*8+(k+1) % 8, (a+1)*8+k) for a in range(3) for k in range(8)]], 'train')
    for x in (-3.8, 3.8):
        p.box((x-1.1, x+1.1), (-.95, .95), (.12, .42), 'iron')
        for d in (-.7, .7):
            p.rod((x+d, -.85, .3), (x+d, .85, .3), .3, 'iron', 16)
    p.box((-2, 2), (-.8, .8), (3.45, 3.68), 'box')
    return p


def street_lamp():
    """A lamp that fills its battery by day. The arm looks at -Y."""
    p = Shape()
    p.box((-.2, .2), (-.2, .2), (0, .25), 'raw')
    p.rod((0, 0, .2), (0, 0, 6.2), .06, 'post', 12)
    p.rod((0, 0, 5.9), (0, -1.5, 6.25), .035, 'post', 10)
    p.box((-.13, .13), (-1.95, -1.35), (6.22, 6.3), 'box')
    p.box((-.1, .1), (-1.9, -1.42), (6.2, 6.22), 'lamp')
    lean = lambda x, y, z: (x, y*cos(.35)-z*sin(.35), 6.45+y*sin(.35)+z*cos(.35))
    bar(p, (-.5, .5), (-.35, .35), (0, .04), 'solar', lean, back='box', ground=True)
    p.rod((0, 0, 6.1), (0, 0, 6.45), .03, 'post', 8)
    bar(p, (-.16, .16), (.05, .25), (2.6, 3.1), 'box', back='box')
    return p


def utility_pole():
    """A concrete pole with the cables to the next one, 12 m further along X."""
    p = Shape()
    p.lathe([(.17, 0), (.1, 9.2)], 'raw', 14)
    for z, w in ((8.7, .9), (7.5, .6)):
        p.box((-.05, .05), (-w, w), (z-.05, z+.05), 'raw')
    p.rod((0, .42, 6.1), (0, .42, 7.0), .24, 'box', 16)
    p.box((-.05, .05), (.08, .3), (6.3, 6.4), 'iron')
    bar(p, (-.14, .14), (-.24, -.1), (2.2, 2.7), 'box', back='box')
    n = (10, 5, 3)[p.level]
    lines = [(y, 8.8, .45, .012) for y in (-.8, -.3, .3, .8)]+[(y, 7.55, .6+.12*i, .011+.004*(i % 3)) for i, y in enumerate((-.55, -.5, -.42, -.35, .4, .5))]
    for y, z, sag, r in lines:
        at = lambda u: (12*u, y, z-sag*4*u*(1-u))
        for i in range(n):
            super(Shape, p).rod(at(i/n), at((i+1)/n), r, 'rubber', (5, 4, 3)[p.level])
        if p.level == 0 and z > 8:
            p.rod((0, y, 8.72), (0, y, 8.82), .035, 'trim', 8)
    return p


def ficus():
    """A street ficus, pruned round as gardeners do all along the coast."""
    p = Shape()
    p.rod((0, 0, 0), (.05, .02, 1.3), .11, 'bark', 12)
    for x, y in ((.45, .2), (-.35, .35), (.05, -.45)):
        p.rod((.05, .02, 1.2), (x, y, 2.2), .06, 'bark', 8)
    n, m = ((28, 16), (14, 8), (8, 5))[p.level]
    points = []
    for j in range(1, m):
        a = pi*j/m
        for i in range(n):
            t = 2*pi*i/n
            x, y, z = sin(a)*cos(t), sin(a)*sin(t), -cos(a)
            r = 1+.09*sin(5*x+3*z+1)*cos(4*y-2*z)+.06*sin(9*y+7*x)+.04*sin(15*z+11*x+5*y)
            points.append((1.35*r*x, 1.35*r*y, 2.95+1.05*r*z))
    rows = m-1
    faces = [(a*n+k, a*n+(k+1) % n, (a+1)*n+(k+1) % n, (a+1)*n+k) for a in range(rows-1) for k in range(n)]
    p.solid(points, [tuple(reversed(range(n))), *faces, tuple(range((rows-1)*n, rows*n))], 'leaf')
    return p


def wheel(p, x, y, r, w):
    p.rod((x, y-w/2, r), (x, y+w/2, r), r, 'tyre', 18)
    if p.level < 2:
        p.rod((x, y-w/2-.006, r), (x, y+w/2+.006, r), r*.58, 'steel', 12)


def body(p, rows, width, kind):
    """A car body: an outline in X and Z that gets narrower towards the top."""
    n = len(rows)
    half = [(x, width(z), z) for x, z in rows]
    points = [(x, -w, z) for x, w, z in half]+[(x, w, z) for x, w, z in half]
    p.solid(points, [tuple(range(n)), tuple(reversed(range(n, 2*n))), *[(i, i+n, (i+1) % n+n, (i+1) % n) for i in range(n)]], kind)


def robotaxi():
    """A boxy taxi without a driver, 3.9 m long. It drives to +X."""
    p = Shape()
    body(p, [(-1.9, .28), (1.85, .28), (1.95, .5), (1.9, .85), (1.72, .98), (-1.92, .98), (-1.95, .5)], lambda z: .86, 'car')
    wide = lambda z: .86-.13*(z-.98)
    body(p, [(-1.86, .98), (1.66, .98), (1.2, 1.72), (-1.72, 1.72)], wide, 'glass')
    body(p, [(-1.76, 1.72), (1.24, 1.72), (1.12, 1.8), (-1.66, 1.8)], lambda z: .78, 'car')
    for s in (-1, 1):
        for x0, x1 in ((-1.86, -1.7), (-.28, -.14), (1.1, 1.24)):
            y = s*.84
            p.box((x0, x1), sorted((y-.03*s, y+.012*s)), (.98, 1.74) if x1 < 1 else (.98, 1.5), 'car')
        for x in (-1.25, 1.22):
            wheel(p, x, s*.78, .31, .2)
        p.box((1.88, 1.955), sorted((s*.45, s*.75)), (.62, .72), 'lamp')
        p.box((-1.955, -1.9), sorted((s*.5, s*.8)), (.66, .84), 'tail')
    p.box((-.5, -.2), (-.35, .35), (1.8, 1.98), 'box')
    p.box((-.512, -.19), (-.3, .3), (1.84, 1.94), 'lamp')
    p.rod((.6, 0, 1.8), (.6, 0, 1.95), .09, 'iron', 12)
    return p


def mototaxi():
    """Three wheels, a canvas roof and a bench. It drives to +X."""
    p = Shape()
    wheel(p, 1.05, 0, .25, .1)
    for s in (-1, 1):
        wheel(p, -.75, s*.55, .25, .12)
        p.rod((1.05, s*.08, .25), (.72, s*.08, .95), .02, 'iron', 8)
        p.rod((-.1, s*.56, .45), (.05, s*.56, 1.6), .018, 'moto', 8)
        p.rod((-1.2, s*.56, .45), (-1.2, s*.56, 1.6), .018, 'moto', 8)
        bar(p, (-1.22, -.35), sorted((s*.55, s*.6)), (.4, .95), 'moto', back='moto')
        p.box((-1.235, -1.22), sorted((s*.35, s*.52)), (.5, .6), 'tail')
    bar(p, (-1.2, .3), (-.55, .55), (.36, .42), 'iron', back='iron', ground=True)
    bar(p, (-1.22, -1.17), (-.55, .55), (.42, 1.25), 'moto', back='moto')
    p.box((-1.12, -.65), (-.5, .5), (.42, .75), 'cloth')
    p.box((-1.17, -1.05), (-.5, .5), (.75, 1.15), 'cloth')
    top = lambda x, y, z: (x, y, z+.16*(1-(y/.62)**2))
    bar(p, (-1.3, -.5, .15), np.linspace(-.62, .62, (9, 5, 3)[p.level]), (1.58, 1.61), 'tarp', top, back='tarp', ground=True)
    bar(p, (.1, .78), (-.1, .1), (.38, .72), 'iron', back='iron', ground=True)
    bar(p, (-.05, .5), (-.14, .14), (.72, .82), 'rubber', back='rubber', ground=True)
    bar(p, (.5, .8), (-.12, .12), (.72, .92), 'moto', back='moto', ground=True)
    p.rod((.72, -.34, 1.02), (.72, .34, 1.02), .014, 'iron', 8)
    p.rod((.86, 0, .86), (.95, 0, .86), .075, 'lamp', 12)
    bar(p, (.9, 1.2), (-.07, .07), (.5, .53), 'moto', back='moto', ground=True)
    return p


def pier(p, top, reach):
    """A round pier and the head that carries the deck. `reach` is how far the head goes to each side."""
    ring = [(.66*cos(t), .66*sin(t)) for t in np.linspace(0, 2*pi, (21, 13, 9)[p.level])[:-1]]
    p.prism(ring, (0, top-1.25), 'raw')
    p.solid([(x, y, z) for z, w, d in ((top-1.25, .75, .75), (top-.25, .9, reach), (top, .9, reach)) for x, y in ((-w, -d), (w, -d), (w, d), (-w, d))],
            [(3, 2, 1, 0), (8, 9, 10, 11), *[(a*4+k, a*4+(k+1) % 4, (a+1)*4+(k+1) % 4, (a+1)*4+k) for a in (0, 1) for k in range(4)]], 'raw')


def screen(p, x0, x1, y, s):
    """The side of a platform: red steel with a rail, and open above. `s` is the side of the track, 1 or -1."""
    p.box((x0, x1), sorted((y, y+s*.06)), (9.52, 10.45), 'red')
    p.box((x0, x1), sorted((y-s*.02, y+s*.08)), (10.45, 10.52), 'post')
    for x in (x0, x1):
        p.box(sorted((x, x+(.06 if x == x0 else -.06))), sorted((y-s*.012, y+s*.072)), (9.52, 10.45), 'post')


def metro_platform():
    """12 m of station on one pier: track, and a platform on each side 9.5 m above the street."""
    p = Shape()
    pier(p, 7.8, 4.7)
    p.grid(spaced(-6, 6, 3), [-5.5, -1.6, -1.5, 1.5, 1.6, 5.5], [7.8, 8.9, 9.0, 9.5],
           lambda x, y, z: abs(y) < 1.6 if z < 8.9 else z < 9 or abs(y) > 1.5, 'raw', back='raw', ground=True)
    for x in (-4.5, -1.5, 1.5, 4.5):
        for s in (-1, 1):
            # Ribs below the platforms.
            p.solid([(a, s*b, c) for a in (x-.12, x+.12) for b, c in ((1.6, 8.0), (1.6, 8.9), (5.4, 8.9), (5.4, 8.75))],
                    [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], 'raw')
    for s in (-1, 1):
        bar(p, spaced(-6, 6, 3), sorted((s*1.5, s*5.5)), (9.5, 9.52), 'terrazzo', back='terrazzo', ground=True)
        p.box((-6, 6), sorted((s*.72, s*.79)), (9.0, 9.16), 'rebar')
        screen(p, -4.4, 4.4, s*5.36, s)
        p.box((-1.4, 1.4), sorted((s*4.75, s*5.2)), (9.93, 9.98), 'wood')
        for x in (-1.1, 1.1):
            p.box((x-.04, x+.04), sorted((s*4.8, s*5.15)), (9.52, 9.93), 'iron')
    if p.level < 2:
        for i in range(16):
            x = -5.625+i*.75
            p.box((x-.12, x+.12), (-1.1, 1.1), (9.0, 9.05), 'raw')
    return p


def metro_platform_roof():
    """The arched roof of 12 m of station, with its posts, lamps and solar panels."""
    p = Shape()
    for s in (-1, 1):
        p.box((-2.2, 2.2), sorted((s*3.3, s*3.42)), (12.55, 12.62), 'tube')
        p.box((-2.3, 2.3), sorted((s*3.27, s*3.45)), (12.62, 12.68), 'box')
        for x in (-2, 2):
            p.rod((x, s*3.36, 12.66), (x, s*3.36, 14.0), .012, 'iron', 6)
    # The roof is part of a circle of 10 m: 12 m wide, and 2 m higher in the middle than at the sides.
    arch = lambda a, lift=0: ((10+lift)*sin(radians(a)), 4.65+(10+lift)*cos(radians(a)))
    shell = lambda x, a, lift: (x, *arch(a, lift))
    for a, b, kind in ((-36.8, -8, 'ribbed'), (-8, 8, 'clear'), (8, 36.8, 'ribbed')):
        n = max(1, round((b-a)/(4.8*2**p.level)))
        bar(p, spaced(-6, 6, 3), [a+(b-a)*i/n for i in range(n+1)], (0, .05), kind, shell, back=kind, ground=True)
    for x in (-4.5, -1.5, 1.5, 4.5):
        for s in (-1, 1):
            p.rod((x, s*5.2, 9.52), (x, s*5.2, 13.1), .065, 'post', 10)
        n = (14, 8, 5)[p.level]
        line = [(x, *arch(-36+72*i/n, -.1)) for i in range(n+1)]
        for a, b in zip(line, line[1:]):
            p.rod(a, b, .06, 'post', 8)
    for x in (-3, 0, 3):
        bar(p, (x-1.3, x+1.3), (12, 18.5, 25), (.12, .16), 'solar', shell, back='box', ground=True)
    return p


def metro_platform_side():
    """3.2 m of platform side, to close a gap where no footbridge starts. At +Y."""
    p = Shape()
    screen(p, -1.6, 1.6, 5.36, 1)
    return p


def metro_platform_end():
    """The end of both platforms. It looks at +X, and x = 0 is where the station stops."""
    p = Shape()
    for s in (-1, 1):
        screen(p, -1.6, 0, s*5.36, s)
        p.box((-.07, -.01), sorted((s*1.62, s*5.34)), (9.52, 10.6), 'red')
        p.box((-.08, 0), sorted((s*1.6, s*5.35)), (10.6, 10.66), 'post')
    return p


def metro_access():
    """From the platform at +Y over the road to the sidewalk: a footbridge, stairs that go down to +X, and a lift."""
    p = Shape()
    y0, y1 = 9.25, 10.95
    bar(p, (-1.5, 1.5), (5.5, y1+.05), (9.15, 9.5), 'raw', back='raw', ground=True)
    bar(p, (-1.5, 1.5), (5.5, y1+.05), (9.5, 9.52), 'terrazzo', back='terrazzo', ground=True)

    def side(x, a, b):
        p.box((x-.03, x+.03), (a, b), (9.52, 10.5), 'red')
        p.box((x-.045, x+.045), (a, b), (10.5, 10.56), 'post')
    side(-1.47, 5.5, y0)
    side(1.47, 5.5, y0)
    p.box((-1.5, 1.5), (y1-.01, y1+.05), (9.52, 10.5), 'red')
    p.box((-1.5, 1.5), (y1-.025, y1+.065), (10.5, 10.56), 'post')
    bar(p, (-1.75, 1.75), (5.95, y1+.25), (12.35, 12.42), 'ribbed', back='ribbed', ground=True)
    for x in (-1.4, 1.4):
        for y in (6.2, y0-.1, y1):
            p.rod((x, y, 9.52), (x, y, 12.35), .05, 'post', 8)
        p.rod((x*.8, (y0+y1)/2, 0), (x*.8, (y0+y1)/2, 9.15), .2, 'raw', 14)
    p.box((-.6, .6), (7.4, 7.5), (12.28, 12.35), 'tube')
    # 55 steps of 17 x 28 cm in three flights.
    x, z, rise, tread = 1.5, 9.52, .1703, .28
    flights = []
    for steps in (19, 18, 18):
        start = (x, z)
        for i in range(steps):
            z -= rise
            if i < steps-1:
                p.box((x, x+tread+.02), (y0, y1), (z-.06, z), 'raw')
                p.box((x-.005, x+.02), (y0, y1), (z, z+rise-.06), 'raw')
                x += tread
        flights.append((start, (x, z)))
        if steps != 18 or len(flights) < 3:
            p.box((x, x+1.3), (y0, y1), (z-.16, z), 'raw')
            p.rod((x+.65, (y0+y1)/2, 0), (x+.65, (y0+y1)/2, z-.16), .17, 'raw', 14)
            x += 1.3
    for (xa, za), (xb, zb) in flights:
        for y in (y0-.03, y1+.03):
            for lift, r, kind in ((-.28, .11, 'post'), (.98, .03, 'post'), (.55, .016, 'iron')):
                p.rod((xa, y, za+lift), (xb, y, zb+lift), r, kind, 8)
            n = 6 if p.level == 0 else 3
            for i in range(n+1):
                u = (i+.02)/(n+.04)
                a, b = xa+(xb-xa)*u, za+(zb-za)*u
                p.rod((a, y, b-.25), (a, y, b+.98), .016, 'iron', 6)
    # The lift.
    a, b = -3.45, -1.62
    for x in (a, b):
        for y in (y0, y1):
            p.box((x-.06, x+.06), (y-.06, y+.06), (0, 12.5), 'post')
    for z in (0, 2.7, 5.8, 9.35, 12.4):
        p.box((a, b), (y0-.05, y0+.05), (z, z+.15), 'post')
        p.box((a, b), (y1-.05, y1+.05), (z, z+.15), 'post')
        p.box((a-.05, a+.05), (y0+.06, y1-.06), (z, z+.15), 'post')
    p.box((a+.06, b-.06), (y0-.01, y0+.01), (.15, 12.4), 'glass')
    p.box((a+.06, b-.06), (y1-.01, y1+.01), (.15, 12.4), 'glass')
    p.box((a-.01, a+.01), (y0+.06, y1-.06), (.15, 12.4), 'glass')
    p.box((b-.01, b+.01), (y0+.06, y1-.06), (2.6, 9.35), 'glass')
    p.box((a-.15, b+.15), (y0-.15, y1+.15), (12.55, 12.68), 'box')
    p.box((a+.2, b-.2), (y0+.2, y1-.2), (3.6, 5.9), 'steel')
    p.box((a+.25, b-.25), (y0+.19, y0+.2), (4.4, 5.6), 'tube')
    return p


def metro_name(kind='name'):
    """A name board of 9 x 1 m. Its back is the wall line."""
    p = Shape()
    p.box((-4.5, 4.5), (-.16, -.04), (.03, .97), kind)
    for x in (-3.5, 0, 3.5):
        p.box((x-.05, x+.05), (-.04, 0), (.1, .9), 'iron')
    return p


def metro_totem():
    p = Shape()
    p.rod((0, 0, 0), (0, 0, 2.5), .05, 'post', 10)
    p.box((-.4, .4), (-.07, .07), (2.5, 3.3), 'roundel')
    p.box((-.2, .2), (-.2, .2), (0, .06), 'post')
    return p


EXTRAS = {name: (26+i, make) for i, (name, make) in enumerate((
    ('metro-track', metro_track), ('metro-train', metro_train), ('street-lamp', street_lamp), ('utility-pole', utility_pole),
    ('ficus', ficus), ('robotaxi', robotaxi), ('mototaxi', mototaxi),
    ('metro-platform', metro_platform), ('metro-platform-side', metro_platform_side), ('metro-platform-end', metro_platform_end),
    ('metro-access', metro_access), ('metro-name', metro_name), ('metro-totem', metro_totem),
    ('metro-platform-roof', metro_platform_roof), ('metro-name-vieja', lambda: metro_name('name_vieja'))))}
MAKE = dict(zip([name for name, *_ in blockout.PIECES], (
    road_straight, road_crossing, road_junction, sidewalk, sidewalk_corner, plaza_energy, shop_open, shop_shutter, shop_grille, street_door, corner_ground,
    wall_window, wall_balcony, wall_side, corner_upper, roof, parapet, parapet_corner, rebar_column, water_tank, market_stall, market_counter, market_roof, sign, roof_corner)))
PIECES = {name: (i+1, make) for i, (name, make) in enumerate(MAKE.items())}


def solid_mesh(name, p):
    """Points and faces to a mesh, with the free edges rounded. Edges where two modules meet stay sharp."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(p.points, [], p.faces)
    for kind in KINDS:
        mesh.materials.append(bpy.data.materials.new(kind))
    for face, kind in zip(mesh.polygons, p.kinds):
        face.material_index = KINDS.index(kind)
    b = bmesh.new()
    b.from_mesh(mesh)
    hidden = b.faces.layers.int.new('hidden')
    b.faces.ensure_lookup_table()
    for i in p.hidden:
        b.faces[i][hidden] = 1
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    low, high = np.min(p.points, 0), np.max(p.points, 0)
    top = FLOOR if high[2] > 2 else 99

    def joint(e):
        """Both ends lie on the same side of the module."""
        p, q = (v.co for v in e.verts)
        planes = [(0, -M/2), (0, M/2), (1, M/2)]+([(2, 0), (2, top)] if top < 99 else [])
        return any(abs(p[i]-at) < 1e-4 and abs(q[i]-at) < 1e-4 for i, at in planes)
    soft = {KINDS.index(k) for k in SHARP}
    edges = [e for e in b.edges if not p.level and e.is_manifold and all(f.material_index in soft for f in e.link_faces)
             and e.calc_face_angle(0) > radians(40) and not joint(e)]
    if edges:
        bmesh.ops.bevel(b, geom=edges, offset=.008, segments=2, profile=.5, affect='EDGES', clamp_overlap=True, material=-1)
    bmesh.ops.triangulate(b, faces=[f for f in b.faces if len(f.verts) > 4])
    b.to_mesh(mesh)
    b.free()
    return mesh


def unwrap(ob):
    mesh = ob.data
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.select_all(action='DESELECT')
    ob.select_set(True)
    bpy.ops.object.shade_smooth_by_angle(angle=radians(40))
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.smart_project(angle_limit=radians(50), island_margin=0, scale_to_bounds=False, correct_aspect=True)
    bpy.ops.object.mode_set(mode='OBJECT')
    uv, hidden = mesh.uv_layers.active.data, mesh.attributes['hidden'].data
    for f in mesh.polygons:
        if hidden[f.index].value:
            for i in f.loop_indices:
                uv[i].uv *= .25
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.select_all(action='SELECT')
    bpy.ops.uv.pack_islands(rotate=True, rotate_method='CARDINAL', scale=True, margin_method='FRACTION', margin=.0025, shape_method='AABB')
    bpy.ops.object.mode_set(mode='OBJECT')


def bake(ob):
    """Ambient occlusion, and how near a texel is to an edge."""
    size, scene = TEXTURE//2, bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = 'CPU', 16, False
    scene.render.bake.margin = 4
    if not scene.world:
        scene.world = bpy.data.worlds.new('world')
    scene.world.light_settings.distance = .6
    out = []
    for what in ('AO', 'EMIT'):
        image = bpy.data.images.new(what, size, size, float_buffer=True, is_data=True)
        for m in ob.data.materials:
            m.use_nodes = True
            nodes, links = m.node_tree.nodes, m.node_tree.links
            nodes.clear()
            target = nodes.new('ShaderNodeTexImage')
            target.image = image
            nodes.active = target
            end = nodes.new('ShaderNodeOutputMaterial')
            if what == 'AO':
                links.new(nodes.new('ShaderNodeBsdfDiffuse').outputs[0], end.inputs[0])
                continue
            bevel, here, dot, turn, glow = (nodes.new(f'ShaderNode{n}') for n in ('Bevel', 'NewGeometry', 'VectorMath', 'Math', 'Emission'))
            bevel.samples, bevel.inputs['Radius'].default_value = 8, .03
            dot.operation, turn.operation = 'DOT_PRODUCT', 'SUBTRACT'
            turn.inputs[0].default_value = 1
            links.new(bevel.outputs[0], dot.inputs[0])
            links.new(here.outputs['True Normal'], dot.inputs[1])
            links.new(dot.outputs['Value'], turn.inputs[1])
            links.new(turn.outputs[0], glow.inputs[0])
            links.new(glow.outputs[0], end.inputs[0])
        bpy.ops.object.bake(type=what)
        pixels = np.empty(size*size*4, np.float32)
        image.pixels.foreach_get(pixels)
        small = pixels.reshape(size, size, 4)[..., 0]
        out.append(np.clip(ndimage.zoom(ndimage.gaussian_filter(small, .7), TEXTURE/size, order=1), 0, 1))
    return out


def raster(mesh):
    """For every texel: the place, the way it looks, and the material. Row 0 is the bottom, as in Blender."""
    mesh.calc_loop_triangles()
    uv = np.empty(len(mesh.loops)*2)
    mesh.uv_layers.active.data.foreach_get('uv', uv)
    uv = uv.reshape(-1, 2)*TEXTURE-.5
    place, look, kind = np.zeros((TEXTURE, TEXTURE, 3)), np.zeros((TEXTURE, TEXTURE, 3)), np.full((TEXTURE, TEXTURE), -1)
    texels = metres = 0
    for t in mesh.loop_triangles:
        q = uv[list(t.loops)]
        co = np.array([mesh.vertices[v].co for v in t.vertices])
        x0, y0 = np.maximum(np.floor(q.min(0)).astype(int), 0)
        x1, y1 = np.minimum(np.ceil(q.max(0)).astype(int), TEXTURE-1)
        (ax, ay), (bx, by), (cx, cy) = q
        area = (bx-ax)*(cy-ay)-(cx-ax)*(by-ay)
        if abs(area) < 1e-9 or x1 < x0 or y1 < y0:
            continue
        if kind_is_wall(mesh, t):
            texels, metres = texels+abs(area)/2, metres+t.area
        y, x = np.mgrid[y0:y1+1, x0:x1+1]
        v = ((x-ax)*(cy-ay)-(cx-ax)*(y-ay))/area
        w = ((bx-ax)*(y-ay)-(x-ax)*(by-ay))/area
        inside = (v >= -1e-3) & (w >= -1e-3) & (v+w <= 1+1e-3)
        ys, xs = y[inside], x[inside]
        v, w = v[inside][:, None], w[inside][:, None]
        place[ys, xs] = co[0]*(1-v-w)+co[1]*v+co[2]*w
        look[ys, xs] = t.normal
        kind[ys, xs] = t.material_index
    return place, look, kind, (texels/metres)**.5


def kind_is_wall(mesh, t):
    return not mesh.attributes['hidden'].data[t.polygon_index].value


def paint(mesh, notes, ao, edge, patterns):
    place, look, kind, density = raster(mesh)
    colour, height = np.zeros((TEXTURE, TEXTURE, 3)), np.zeros((TEXTURE, TEXTURE))
    rough, metal = np.ones((TEXTURE, TEXTURE)), np.zeros((TEXTURE, TEXTURE))
    glow = np.zeros((TEXTURE, TEXTURE, 3))
    for number, name in enumerate(KINDS):
        on = kind == number
        if not on.any():
            continue
        (x, y, z), n = place[on].T, look[on]
        curved = notes.get('round')
        if curved is True or curved and name in curved:
            dx, dy = x+M/2, y-M/2
            angle, radius = np.arctan2(dy, dx), np.hypot(dx, dy)
            out = np.stack([np.cos(angle), np.sin(angle)], 1)
            s, d = (np.degrees(angle)+90)/90*ARC, M-radius
            n = np.stack([n[:, 1]*out[:, 0]-n[:, 0]*out[:, 1], -(n[:, :2]*out).sum(1), n[:, 2]], 1)
            # The pattern of a flat wall starts at x = -1.5.
            s = s-M/2
            shifted = dict(notes, ledges=[(a-M/2, b-M/2, h, l) for a, b, h, l in notes.get('ledges', ())], corners=[(a-M/2, h) for a, h in notes.get('corners', ())])
        else:
            s, d, shifted = x, y, notes
        spots = surface.Spots(patterns, s, d, z, n, ao[on], edge[on], shifted)
        colour[on] = surface.KINDS[name](spots)
        height[on], rough[on], metal[on] = spots.height, spots.rough, spots.metal
        if spots.glow is not None:
            glow[on] = spots.glow
    # Spread every island over the empty texels around it, so nothing shines through at a distance.
    near = ndimage.distance_transform_edt(kind < 0, return_distances=False, return_indices=True)
    colour, height, rough, metal, ao, glow = (a[tuple(near)] for a in (colour, height, rough, metal, ao, glow))
    dv, du = np.gradient(height*density*1.3)
    normal = np.stack([-du, -dv, np.ones_like(du)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    orm = np.stack([.35+.65*ao, rough, metal], -1)
    return colour, normal*.5+.5, orm, glow if glow.any() else None, density


def finish(ob, maps, name, folder):
    mesh = ob.data
    images = []
    for label, pixels in zip(('colour', 'normal', 'orm', 'glow'), maps):
        if pixels is None:
            continue
        file = folder/f'{name}-{label}.png'
        Image.fromarray((np.clip(pixels[::-1], 0, 1)*255+.5).astype(np.uint8)).save(file)
        image = bpy.data.images.load(str(file))
        image.colorspace_settings.name = 'sRGB' if label in ('colour', 'glow') else 'Non-Color'
        images.append(image)
    mesh.materials.clear()
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    shader = nodes['Principled BSDF']
    textures = [nodes.new('ShaderNodeTexImage') for _ in images]
    for node, image in zip(textures, images):
        node.image = image
    links.new(textures[0].outputs[0], shader.inputs['Base Color'])
    relief = nodes.new('ShaderNodeNormalMap')
    links.new(textures[1].outputs[0], relief.inputs['Color'])
    links.new(relief.outputs[0], shader.inputs['Normal'])
    split = nodes.new('ShaderNodeSeparateColor')
    links.new(textures[2].outputs[0], split.inputs[0])
    links.new(split.outputs['Green'], shader.inputs['Roughness'])
    links.new(split.outputs['Blue'], shader.inputs['Metallic'])
    if len(images) > 3:
        links.new(textures[3].outputs[0], shader.inputs['Emission Color'])
        shader.inputs['Emission Strength'].default_value = 1
    mesh.materials.append(m)
    mesh.polygons.foreach_set('material_index', [0]*len(mesh.polygons))
    mesh.attributes.remove(mesh.attributes['hidden'])


def add_occlusion(path):
    """Blender leaves out the occlusion that is in the red channel. Say so in the file."""
    data = path.read_bytes()
    size = struct.unpack('<I', data[12:16])[0]
    doc = json.loads(data[20:20+size])
    for m in doc['materials']:
        m['occlusionTexture'] = dict(index=m['pbrMetallicRoughness']['metallicRoughnessTexture']['index'])
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    rest = data[20+size:]
    path.write_bytes(b'glTF'+struct.pack('<II', 2, 20+len(text)+len(rest))+struct.pack('<I', len(text))+b'JSON'+text+rest)


def build(out, name, level, patterns):
    """Make one file. A simpler version is left out if it would save less than a quarter of the triangles."""
    global TEXTURE
    began = time.monotonic()
    Shape.level, TEXTURE = level, 2048 >> level
    number, make = {**PIECES, **EXTRAS}[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    p = make()
    mesh = solid_mesh(name, p)
    mesh.calc_loop_triangles()
    triangles = len(mesh.loop_triangles)
    full = out/f'{number:02}-{name}.json'
    if level:
        before = json.loads(full.read_text())[-1]['triangles']
        if triangles > .75*before:
            print(f'{name}: no LOD{level}, {triangles} triangles after {before}', flush=True)
            return False
    b = bmesh.new()
    b.from_mesh(mesh)
    torn = sum(not e.is_manifold for e in b.edges)
    b.free()
    low, high = np.min(p.points, 0), np.max(p.points, 0)
    box = dict((n, b) for n, _, b in blockout.PIECES).get(name, ((-np.inf, np.inf),)*3)
    wide = [i for i in range(3) if i == 0 and (low[i] < box[i][0]-1e-5 or high[i] > max(box[i][1], 1.6 if 'corner' in name else 0)+1e-5)]
    if torn or wide:
        raise SystemExit(f'{name}: {torn} open edges, x is {low[0]:.4f} to {high[0]:.4f}')
    ob = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(ob)
    unwrap(ob)
    ao, edge = bake(ob)
    *layers, density = paint(mesh, p.notes, ao, edge, patterns)
    maps = out/'maps'
    maps.mkdir(exist_ok=True)
    label = f'{number:02}-{name}'+(f'-lod{level}' if level else '')
    finish(ob, layers, label, maps)
    file = out/f'{label}.glb'
    bpy.ops.export_scene.gltf(filepath=str(file), use_selection=True, export_yup=True, export_tangents=True, export_image_format='JPEG', export_image_quality=88)
    add_occlusion(file)
    rows = json.loads(full.read_text()) if level else []
    rows.append(dict(file=file.name, level=level, triangles=triangles, bytes=file.stat().st_size, size=[round(float(b-a), 3) for a, b in zip(low, high)]))
    full.write_text(json.dumps(rows, indent=1)+'\n')
    print(f'{label}: {triangles} triangles, {density:.0f} texels per metre, {file.stat().st_size/1e6:.1f} MB, {time.monotonic()-began:.0f} s', flush=True)
    return True


def main():
    about = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    about.add_argument('out', type=Path)
    about.add_argument('names', nargs='*', choices=[[], *PIECES, *EXTRAS], metavar='NAME')
    about.add_argument('--paint', default='turquoise', choices=surface.PAINTS)
    about.add_argument('--levels', type=int, default=3, choices=(1, 2, 3))
    a = about.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    surface.set_paint(a.paint)
    patterns = surface.Patterns()
    for name in a.names or PIECES:
        for level in range(a.levels):
            if not build(a.out, name, level, patterns):
                break


if __name__ == '__main__':
    main()
