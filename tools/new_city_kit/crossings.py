"""What crosses valleys, roads and rivers: the large bridge with its stays, ramps, footbridges, the escalator and the lift of the hills, the river in its channel, and the seafront.

The bridge runs along x with its road at z = 0, so that it can hang at any height.
"""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, Build, painted, plain, rail, solid, wavy, window_on
import living  # noqa: F401  for its materials
from solid import unit
from tower import leaves

WIDE = 14.8  # the deck of the large bridge

solid.MATERIALS.update(
    rail_green=(painted(700, '#4f7a5a', .9, .2), 2.5, .6, 0), rail_mint=(painted(701, '#7fa58f', .92, .2), 2.5, .6, 0), stay=(plain(702, '#cfccc2', .1), 2, .6, 0), asphalt=(plain(703, '#4a4b4c', .2, .3), 4, .95, 0),
    bed=(solid.broken(704, '#857a6e', '#b3a897', ((500, 1.), (2500, .6)), .3), 4, .95, 0), brown_water=(plain(705, '#7d6a50', .2, .15), 5, .12, 0), sea_deep=(plain(706, '#3c5a66', .2, .3), 9, .1, 0),
    brick_sand=(solid.masonry(707, '#a98a62', '#c9ab80', 12, 6, False), 1.6, .95, 0), tag_a=(plain(708, '#3f6fae', .2), 2, .9, 0), tag_b=(plain(709, '#c2507f', .2), 2, .9, 0), tag_c=(plain(710, '#d6b23c', .2), 2, .9, 0))


def barrier(b, x0, x1, y, s):
    """A concrete barrier with a low steel rail. s is the side of the road that it closes."""
    b.extrude([(y-.22*s, 0), (y+.18*s, 0), (y+.18*s, .85), (y-.02*s, .85), (y-.08*s, .3)], x0, x1, 'boards')


def deck():
    """12 m of the deck of the large bridge: a hollow concrete box, four lanes, barriers, and a path outside with railings in two greens that never matched."""
    b = Build(701)
    half = WIDE/2
    b.extrude([(-half, -.35), (-half+.1, 0), (half-.1, 0), (half, -.35), (half-2.6, -.75), (3.2, -2.4), (-3.2, -2.4), (-half+2.6, -.75)], -6, 6, 'boards')
    b.box((-6, 6), (-half+2.1, half-2.1), (0, .05), 'asphalt')
    for y in (-half+2.25, half-2.25):
        b.box((-6, 6), (y-.06, y+.06), (.05, .058), 'white_line')
    for y in (-.12, .12):
        b.box((-6, 6), (y-.05, y+.05), (.05, .058), 'yellow_line')
    for y in (-2.6, 2.6):
        for x in (-5.2, -1.2, 2.8):
            b.box((x, x+2), (y-.05, y+.05), (.05, .058), 'white_line')
    for s in (-1, 1):
        barrier(b, -6, 6, s*(half-1.95), s)
        b.box((-6, 6), sorted((s*(half-1.7), s*half)), (0, .12), 'concrete')
        for k, x in enumerate(np.arange(-6, 6, 2.)):
            kind = 'rail_green' if (k+(s > 0)) % 3 else 'rail_mint'
            for z in (.45, .8, 1.15):
                b.beam((x, s*(half-.1), .12+z), (x+2, s*(half-.1), .12+z), .05, kind)
            b.beam((x, s*(half-.1), .1), (x, s*(half-.1), 1.3), .07, kind)
            for q in np.arange(x+.25, x+2, .25):
                b.beam((q, s*(half-.1), .57), (q, s*(half-.1), 1.27), .022, kind)
    b.box((-5.95, -5.85), (-half+2.1, half-2.1), (.05, .07), 'rubber')
    b.pipe([(3, half-1.75, 0), (3, half-1.75, 7.2), (3, half-2.4, 7.9), (3, half-4.0, 8.1)], [.11, .08, .06, .05], 'galv', 10)
    b.box((2.85, 3.15), (half-4.7, half-3.9), (8.02, 8.14), 'galv')
    b.box((2.9, 3.1), (half-4.65, half-3.95), (8.0, 8.03), 'line_light')
    return b


def pylon():
    """The tower of the large bridge, like a letter A, 42 m above the road and 26 m below it, with twenty stays that reach 60 m to each side. Put `bridge-deck` through it."""
    b = Build(702)
    half = WIDE/2
    path = lambda s: [(0, s*3.4, -26), (0, s*9.6, -1.5), (0, s*8.6, 6), (0, s*2.0, 29), (0, s*1.2, 42)]
    for s in (-1, 1):
        p = path(s)
        for a, c, w, t in zip(p, p[1:], (3.2, 2.8, 2.5, 2.2), (2.6, 2.3, 2.0, 1.9)):
            b.beam(a, c, w, 'boards', t)
        b.box((-1.6, 1.6), sorted((s*8.3, s*10.9)), (-3.0, -.2), 'boards')
    b.beam((0, -9.4, -3.6), (0, 9.4, -3.6), 2.6, 'boards', 1.8)
    b.beam((0, -2.0, 29.2), (0, 2.0, 29.2), 2.4, 'boards', 1.6)
    b.box((-1.15, 1.15), (-2.2, 2.2), (30, 43), 'boards')
    b.box((-1.3, 1.3), (-2.35, 2.35), (43, 43.5), 'concrete')
    b.box((-4.5, 4.5), (-7, 7), (-29, -25.5), 'boards')
    b.at(0, 0, 43.5).lathe([(.16, 0), (.16, .5), (.01, .55)], 'red', 10)
    b.at()
    for s in (-1, 1):
        for d in (-1, 1):
            for i in range(5):
                top, low = np.array([d*.9, s*1.9, 31.5+i*2.5]), np.array([d*(12+i*12), s*(half-1.2), .1])
                way = unit(top-low)
                b.pipe([low+way*2.2, top], .075, 'stay', 8)
                b.pipe([low, low+way*2.3], [.19, .12], 'galv', 10)
                b.box((low[0]-.35, low[0]+.35), sorted((low[1]-.3, low[1]+.3)), (-.1, .25), 'concrete')
    rng = b.rng
    for i in range(12):  # tags, as high as an arm reaches
        s = rng.choice((-1, 1))
        x, z = rng.uniform(-3.5, 2.5), rng.uniform(-28.6, -26.6)
        b.box((x, x+rng.uniform(.5, 1.4)), sorted((s*7, s*7.02)), (z, z+rng.uniform(.3, .8)), ('tag_a', 'tag_b', 'tag_c')[i % 3])
    return b


def pier():
    """A ribbed pier for the deck where there are no stays, 24 m high. Its top is at z = -2.4. Sink it in the ground where the valley is less deep."""
    b = Build(703)
    b.extrude([(-3.3, -2.4), (3.3, -2.4), (3.3, -3.4), (1.5, -5.6), (-1.5, -5.6), (-3.3, -3.4)], -1.2, 1.2, 'boards')
    b.box((-1.0, 1.0), (-1.5, 1.5), (-26.4, -5.5), 'boards')
    for y in (-1.5, -.75, 0, .75, 1.5):
        b.box((-1.18, 1.18), (y-.16, y+.16), (-26.4, -5.5), 'boards')
    b.box((-2.4, 2.4), (-3, 3), (-27.4, -25.8), 'boards')
    return b


def ramp_curve():
    """A quarter turn of an access ramp, 8 m wide, with a middle radius of 24 m, on one round pier. Tilt it to climb. Its road is at z = 0."""
    b = Build(704)
    t = np.linspace(0, pi/2, 19)
    def ring(r, z):
        return [(r*cos(a), r*sin(a), z) for a in t]
    lines = [(20, -.35), (20.1, 0), (27.9, 0), (28, -.35), (26.2, -.6), (25.2, -1.5), (22.8, -1.5), (21.8, -.6), (20, -.35)]
    for (r, z), (q, w) in zip(lines, lines[1:]):
        b.sheet([ring(r, z), ring(q, w)][::-1], 'boards')
    b.sheet([ring(20.6, .04), ring(27.4, .04)][::-1], 'asphalt')
    for r in (20.8, 27.2):
        b.sheet([ring(r-.06, .05), ring(r+.06, .05)][::-1], 'white_line')
    for a, c in zip(t[::2], t[2::2]):
        if round(a*100) % 2 == 0:
            b.beam((24*cos(a), 24*sin(a), .05), (24*cos((a+c)/2), 24*sin((a+c)/2), .05), .1, 'yellow_line', .012)
    for r, s in ((20.3, -1), (27.7, 1)):
        for p, q in (((r-.18*s, 0), (r-.06*s, .85)), ((r-.06*s, .85), (r+.14*s, .85)), ((r+.14*s, .85), (r+.18*s, 0))):
            g = [ring(*p), ring(*q)]
            b.sheet(g[::-1] if s > 0 else g, 'boards')
        b.pipe(ring(r, 1.1), .05, 'galv', 6, ends=False)
        for a in t[::2]:
            b.beam((r*cos(a), r*sin(a), .8), (r*cos(a), r*sin(a), 1.1), .06, 'galv')
    c = 24*cos(pi/4)
    b.at(c, c, 0).lathe([(.95, -9), (.85, -3.2), (1.9, -1.5)], 'boards', 28)
    b.at()
    return b


def spiral():
    """The spiral end of a footbridge: a ramp of one and a half turns that climbs 5.5 m, 2.4 m wide, on thin columns, with agaves in the middle."""
    b = Build(705)
    turns, r0, r1, rise = 1.5, 6.3, 8.7, 5.5
    t = np.linspace(0, turns*2*pi, 73)
    z = rise*t/t[-1]
    line = lambda r, dz: np.stack([r*np.cos(t), r*np.sin(t), z+dz], 1)
    for (r, a), (q, c) in (((r0, 0), (r1, 0)), ((r1, 0), (r1, -.28)), ((r1, -.28), (r0, -.28)), ((r0, -.28), (r0, 0))):
        b.sheet([line(r, a), line(q, c)][::-1], 'boards' if a or c else 'concrete')
    for r in (r0+.05, r1-.05):
        for h in (.35, .7, 1.05):
            b.pipe(line(r, h), .025 if h < 1 else .04, 'galv' if h < 1 else 'teal', 6, ends=False)
        for i in range(0, 73, 3):
            p = line(r, 0)[i]
            b.beam(p, p+(0, 0, 1.05), .05, 'galv')
    for i in range(8, 73, 8):
        p = line((r0+r1)/2, -.28)[i]
        if p[2] > .5:
            b.pipe([(p[0], p[1], -.2), tuple(p)], .17, 'boards', 12)
            way = unit(np.array([p[0], p[1], 0]))
            b.beam(p-way*1.0-(0, 0, .12), p+way*1.0-(0, 0, .12), .26, 'boards')
    b.at().lathe([(5.0, 0), (5.0, .4), (4.75, .4), (4.75, .28)], 'boards', 36)
    b.lathe([(4.75, .3), (.01, .34)], 'soil', 24)
    for i in range(7):
        a, r = i*2.4, 3.6*((i+.3)/7)**.5
        for k in range(16 if b.level == 0 else 8):
            d, lift = k*2.4, .45+.9*(k/16)
            base = np.array([r*cos(a), r*sin(a), .3])
            way = np.array([cos(d)*cos(lift), sin(d)*cos(lift), sin(lift)])
            side = np.array([-sin(d), cos(d), 0])*.09
            long = .95
            q = [base-side*.6, base+side*.6, base+way*long*.55+side, base+way*long*.55-side]
            tip = base+way*long+(0, 0, .04)
            for w in (q, q[::-1]):
                b.quads(w, 'rail_mint')
            b.add([(q[3], q[2], tip), (q[2], q[3], tip)], 'rail_mint')
    return b


def footbridge():
    """24 m of a footbridge for people and bikes, 5.3 m wide: one walks inside a truss of steel tubes. Its floor is at z = 0, 5.5 m above the road, on a portal at the -x end."""
    b = Build(706)
    wide, high = 2.65, 3.3
    for s in (-1, 1):
        for z in (-.25, high):
            b.pipe([(-12, s*wide, z), (12, s*wide, z)], .13, 'clean', 10, ends=False)
        xs = np.linspace(-12, 12, 13)
        for i, x in enumerate(xs[:-1]):
            b.pipe([(x, s*wide, -.25 if i % 2 else high), (xs[i+1], s*wide, high if i % 2 else -.25)], .07, 'clean', 8)
        for h in (.5, .8, 1.1):
            b.beam((-12, s*(wide-.25), h), (12, s*(wide-.25), h), .045, 'yellow_line' if h > 1 else 'galv')
        for x in np.linspace(-12, 12, 13):
            b.beam((x, s*(wide-.25), 0), (x, s*(wide-.25), 1.1), .05, 'galv')
    for i, x in enumerate(np.linspace(-12, 12, 13)):
        b.beam((x, -wide, -.25), (x, wide, -.25), .14, 'clean')
        b.beam((x, -wide, high), (x, wide, high), .1, 'clean')
        if i < 12:
            b.beam((x, -wide if i % 2 else wide, high), (x+2, wide if i % 2 else -wide, high), .07, 'clean')
    b.box((-12, 12), (-wide+.2, wide-.2), (-.12, 0), 'seat')
    b.box((-12, 12), (-wide+.2, .15), (0, .02), 'track_blue')
    b.box((-12, 12), (.15, .25), (0, .22), 'yellow_line')
    for x in (-10, -4, 2, 8):
        b.box((x, x+1.2), (-1.3, -1.22), (.02, .026), 'white_line')
        b.box((x-.4, x+.4), (-.06, .06), (high-.12, high-.06), 'line_light')
    for s in (-1, 1):
        b.extrude([(s*2.0, -6), (s*2.9, -6), (s*3.0, -.9), (s*2.2, -.9)], -12.4, -11.6, 'boards')
    b.box((-12.5, -11.5), (-3.3, 3.3), (-.95, -.4), 'boards')
    b.board('#cfc08a|#1f4f52|FERIA DEL LIBRO   ENTRADA LIBRE', (-7, -wide-.16, .3), (3, -wide-.16, .3), (-7, -wide-.16, 1.25))
    return b


def escalator():
    """One pair of the escalators that climb the hill barrio, 15 m long and 6 m high: bent orange frames, holed sheet, a clear roof, and a flat landing at both ends. Pairs follow each other."""
    b = Build(707)
    run0, run1, rise = -4.8, 5.4, 6.0
    f = lambda x: np.clip((x-run0)/(run1-run0), 0, 1)*rise
    for y0 in (-1.35, .15):
        for s, y in ((-1, y0), (1, y0+1.2)):
            for x0, x1 in ((run0-.9, run0), (run0, run1), (run1, run1+.9)):
                q = [(x0, y-.04*s*0, f(x0)), (x1, y, f(x1)), (x1, y, f(x1)+.82), (x0, y, f(x0)+.82)]
                b.quads(q, 'galv')
                b.quads(q[::-1], 'galv')
            b.pipe([(run0-.95, y, .5), (run0-.85, y, .88), (run0, y, .9), (run1, y, rise+.9), (run1+.85, y, rise+.88), (run1+.95, y, rise+.5)], .045, 'rubber', 8)
        n = 30
        for i in range(n):  # steps
            x = run0+(run1-run0)*i/n
            w = (run1-run0)/n
            b.box((x, x+w), (y0+.06, y0+1.14), (f(x)-.1, f(x+w)+.02), 'seat')
            b.box((x, x+.03), (y0+.06, y0+1.14), (f(x+w)+.02, f(x+w)+.026), 'yellow_line')
        for x0 in (run0-.95, run1):
            b.box((x0, x0+.95), (y0+.04, y0+1.16), (f(x0)-.05, f(x0)+.03), 'galv')
    b.extrude([(-7.5, -.4), (run0, -.4), (run1, rise-.5), (7.5, rise-.5), (7.5, rise), (run1, rise), (run0, -.02), (-7.5, -.02)][:3]+[(run1, rise-.12), (run0, -.12)], -1.5, 1.5, 'boards', axis='y')
    b.box((-7.5, run0), (-1.7, 1.7), (-.4, 0), 'boards')
    b.box((run1, 7.5), (-1.7, 1.7), (rise-.45, rise), 'boards')
    knots = [-7.2, -4.6, -1.6, 1.4, 4.4, 7.2]
    top = lambda x: f(x)+3.15
    for x in knots:  # bent frames
        b.pipe([(x, -1.85, f(x)-.3), (x, -1.95, f(x)+2.5), (x, -1.5, top(x)), (x, 1.5, top(x)+.25), (x, 1.95, f(x)+2.7), (x, 1.85, f(x)-.3)], .09, 'orange_paint', 8)
    for x0, x1 in zip(knots, knots[1:]):
        for s in (-1, 1):
            q = [(x0, s*1.9, f(x0)+.0), (x1, s*1.9, f(x1)+.0), (x1, s*1.93, f(x1)+1.15), (x0, s*1.93, f(x0)+1.15)]
            b.quads(q, 'orange_sheet')
            b.quads(q[::-1], 'orange_sheet')
            b.beam((x0, s*1.95, f(x0)+2.5), (x1, s*1.95, f(x1)+2.5), .07, 'orange_paint')
        q = [(x0, -2.0, top(x0)-.12), (x1, -2.0, top(x1)-.12), (x1, 1.9, top(x1)+.35), (x0, 1.9, top(x0)+.35)]
        b.quads(q, 'clear')
        b.quads(q[::-1], 'clear')
        b.beam((x0, -2.0, top(x0)-.1), (x1, -2.0, top(x1)-.1), .1, 'orange_paint', .2)
        b.beam((x0, 1.9, top(x0)+.37), (x1, 1.9, top(x1)+.37), .1, 'orange_paint', .2)
    b.board('#cf742c|#f3eee0|TRAMO 4   SUBE', (-7.0, -2.0, 2.0), (-4.9, -2.0, 2.0), (-7.0, -2.0, 2.45))
    return b


def lift():
    """An old public lift for a cliff, 21 m high: a tower of raw concrete with its cabin behind glass, a yellow house on top, and a bridge to the upper street at 15 m on +y."""
    b = Build(708)
    for x in (-1.6, 1.3):
        for y in (-1.6, 1.3):
            b.box((x, x+.3), (y, y+.3), (-.5, 15), 'boards')
    b.box((-1.6, 1.6), (1.45, 1.6), (-.5, 14.9), 'boards')
    for z in (3.2, 6.4, 9.6, 12.8):
        b.box((-1.65, 1.65), (-1.65, 1.65), (z, z+.3), 'boards')
    for s in (-1, 1):
        q = [(s*1.5, -1.5, 0), (s*1.5, 1.5, 0), (s*1.5, 1.5, 15), (s*1.5, -1.5, 15)]
        b.quads(q, 'clear')
        b.quads(q[::-1], 'clear')
    q = [(-1.5, -1.5, 2.8), (1.5, -1.5, 2.8), (1.5, -1.5, 15), (-1.5, -1.5, 15)]
    b.quads(q, 'clear')
    b.quads(q[::-1], 'clear')
    b.box((-1.1, 1.1), (-1.1, 1.1), (7.2, 9.5), 'louvre_red')
    b.box((-.9, .9), (-1.13, -1.1), (8.0, 9.2), 'lit_pane')
    for x in (-.5, .5):
        b.rod((x, 0, 9.5), (x, 0, 15), .02, 'rubber', 5)
    b.box((-2.6, 2.6), (-2.6, 2.6), (14.7, 15), 'boards')
    b.box((-2.3, 2.3), (-2.3, 2.3), (15, 18), 'tower_yellow')
    for s in (-1, 1):
        q = [(-2.8, s*2.8, 17.8), (2.8, s*2.8, 17.8), (2.8, 0, 20.3), (-2.8, 0, 20.3)]
        b.quads(q if s < 0 else q[::-1], 'rust_sheet')
        t = np.array([[(s*2.3, -2.3, 18), (s*2.3, 2.3, 18), (s*2.3, 0, 20.1)]])
        b.add(t if s > 0 else t[:, ::-1], 'tower_yellow')
    for x in (-1.3, 1.3):
        window_on(b, x, -2.3, 15.9, 1.0, 1.4)
    b.box((-1.2, 1.2), (2.3, 11), (14.7, 15), 'boards')
    rail(b, [(-1.15, 2.3, 15), (-1.15, 11, 15)], 'step_paint', 1.05, 1.5)
    rail(b, [(1.15, 2.3, 15), (1.15, 11, 15)], 'step_paint', 1.05, 1.5)
    b.beam((-.9, 2.0, 11.5), (-.9, 7, 14.7), .2, 'galv')
    b.beam((.9, 2.0, 11.5), (.9, 7, 14.7), .2, 'galv')
    b.box((-2.2, 2.2), (-3.4, -1.6), (-.1, CURB), 'concrete')
    b.box((-1.9, 1.9), (-2.9, -1.6), (2.6, 2.8), 'tower_yellow')
    b.box((-.7, .7), (-1.66, -1.6), (CURB, 2.3), 'galv')
    b.board('#cfa63a|#26231f|ASCENSOR DEL CERRO   1 SOL', (-1.8, -2.92, 2.62), (1.8, -2.92, 2.62), (-1.8, -2.92, 2.79))
    return b


def river(ramp=False):
    def make():
        """12 m of the river in its concrete channel, 30 m wide and 5 m deep: a bed of stones with a thin brown stream, the line of the last flood, tags, and weeds. The street is at z = 0."""
        b, n, m = Build(709), wavy(711), wavy(712)
        half, low = 15, -5.0
        xs = np.linspace(-6, 6, 25)
        edge = lambda x, c, p: c+1.0*(n(x/12, p)-.5)
        def bed(x, y):
            stream = np.exp(-((y-edge(x, 1.5, .2))/1.7)**2)
            return low+.5*(n(x/12, y/30)-.5)+.35*(m(x/12*3, y/10)-.5)*(1-stream)-.55*stream
        b.land(xs, np.linspace(-11.6, 11.6, 55), bed, 'bed', shade=lambda x, y: 1.05-.4*np.exp(-((y-edge(x, 1.5, .2))/2.6)**2), smooth=False)
        b.land(xs, np.linspace(-.9, 3.9, 7), lambda x, y: low-.24, 'brown_water')
        b.rocks([(b.rng.uniform(-5.8, 5.8), b.rng.uniform(-11, 11), low-.1, b.rng.uniform(.25, .9)) for _ in range(46)], 'bed')
        for s in (-1, 1):
            q = [(-6, s*11.4, low-.3), (6, s*11.4, low-.3), (6, s*(half-.6), -.0), (-6, s*(half-.6), -.0)]
            p = [np.array(v) for v in q]
            k = .36
            mid = [p[0]+(p[3]-p[0])*k, p[1]+(p[2]-p[1])*k]
            for a, tone in (([p[0], p[1], mid[1], mid[0]], (.62, .55, .45)), ([mid[0], mid[1], p[2], p[3]], (1, 1, 1))):
                b.quads(a if s > 0 else a[::-1], 'boards', shade=np.ones((2, 1, 1))*np.array(tone))
            b.box((-6, 6), sorted((s*(half-.6), s*half)), (-.6, .25), 'boards')
            b.box((-6, 6), sorted((s*half, s*(half+.01))), (-.5, .25), 'boards')
            for x in (-6, 0):
                b.beam(p[0]+(x+6, 0, 0), p[3]+(x+6, 0, 0), .05, 'rubber', .02)
            rail(b, [(-6, s*(half-.3), .25), (6, s*(half-.3), .25)], 'rail_mint' if s < 0 else 'galv', 1.0, 2)
            at = lambda x, v: p[0]+(x+6, 0, 0)+(p[3]-p[0])*v
            right = np.array([1., 0, 0])
            up = unit(p[3]-p[0])
            out = np.array([0, -s*up[2], abs(up[1])])*.02
            words = ('LA 52', 'RÍO VIVO', 'JOTA', 'KATY + LEO') if s < 0 else ('NO AL LITIO', 'NEA', 'AGUA = VIDA', 'TIGRES')
            for i, (word, ink) in enumerate(zip(words, ('#2f5fa0', '#b8456f', '#c9a22c', '#2c2a28'))):
                v, h = b.rng.uniform(.4, .62), b.rng.uniform(.6, .95)
                w = h*(.4+.34*len(word))
                c = at(min(-5.7+i*2.9, 5.8-w), v)+out*(1+.4*i)
                b.board('#9a958b|'+ink+'|'+word, *((c, c+right*w, c+up*h) if s > 0 else (c+right*w, c, c+right*w+up*h)))
            leaves(b, [at(x, .99)+out*5 for x in b.rng.uniform(-5.5, 5.5, 4)], 110, .22, .16, .9)
        if ramp:  # people go down to play between floods
            b.extrude([(-6, low), (6, low), (6, -.1), (-6, low+.1)], 9.0, 13.6, 'boards', axis='y')
            rail(b, [(-6, 9.1, low+.1), (6, 9.1, -.1)], 'galv', 1.0, 2)
        b.at(-3.5, -12.6, low+1.9, tip=pi/2-.6).lathe([(.55, -.1), (.62, -.1), (.62, .5), (.5, .5), (.5, -.1)], 'boards', 18)
        b.lathe([(.5, .1), (.01, .1)], 'dark', 18)
        b.at()
        return b
    return make


def seafront():
    """12 m of the seafront promenade, 15 m deep: the sea and its rocks at -y, a wall with a seat, a walk of bricks in bands, a railing, palms' pits and a cycle track. The street is at +y."""
    b, n, m = Build(712), wavy(713), wavy(714)
    xs = np.linspace(-6, 6, 25)
    b.land(xs, np.linspace(-14, -5, 14), lambda x, y: -2.6+.12*np.sin(y*1.5+x*.3*0)+.1*(n(x/12, y/9)-.5), 'sea_deep')
    b.land(xs, np.linspace(-9.5, -3.2, 22), lambda x, y: -3.4+np.clip((y+9.5)/6.3, 0, 1)*3.0+.9*(m(x/12*2, y/6)-.5)*(y < -3.5), 'rubble', smooth=False)
    b.rocks([(b.rng.uniform(-5.8, 5.8), y, -3.3+(y+9.5)/6.3*2.9, b.rng.uniform(.7, 2.0)) for y in b.rng.uniform(-9.3, -3.9, 52)], 'rock')
    b.box((-6, 6), (-3.5, -2.9), (-3, .62), 'boards')
    b.box((-6, 6), (-2.9, -2.45), (-.3, .5), 'boards')
    for k, (y0, y1, kind) in enumerate(((-2.45, -1.2, 'brick_pave'), (-1.2, -.9, 'pale_stone'), (-.9, .9, 'brick_sand'), (.9, 1.2, 'pale_stone'), (1.2, 2.2, 'brick_pave'))):
        b.box((-6, 6), (y0, y1), (-.3, .15+.001*k), kind)
    for x in (-6, -3, 0, 3):
        b.extrude([(x-.05, .62), (x+.05, .62), (x+.03, 1.5), (x-.03, 1.5)], -3.3, -3.1, 'blue_sign', axis='y')
        b.extrude([(x+.0-.02, 1.45), (x+.02, 1.45), (x+.02, 1.62), (x-.02, 1.62)], -3.35, -3.0, 'blue_sign', axis='y')
    b.pipe([(-6, -3.2, 1.62), (6, -3.2, 1.62)], .05, 'orange_paint', 10, ends=False)
    for z in (.85, 1.1, 1.35):
        b.pipe([(-6, -3.2, z), (6, -3.2, z)], .009, 'galv', 4, ends=False)
    b.box((-6, 6), (2.2, 3.4), (-.3, .1), 'soil')
    for y in (2.2, 3.4):
        b.box((-6, 6), (y-.06, y+.06), (-.3, .24), 'boards')
    leaves(b, [(x, y, .25) for x in np.linspace(-5.7, 5.7, 14) for y in (2.55, 3.05)], 260, .28, .2)
    b.box((-6, 6), (3.4, 6.0), (-.3, .15), 'track')
    for x in (-5.5, -2.5, .5, 3.5):
        b.box((x, x+1.5), (4.65, 4.75), (.15, .156), 'yellow_line')
    b.box((-6, 6), (6.0, 6.3), (-.3, .2), 'yellow_line')
    return b


def mast():
    """A white mast of the seafront, 12 m high, with a steel flag that turns in the wind and a ring of light. Put one every 12 m."""
    b = Build(713)
    b.at().lathe([(.42, 0), (.36, .35), (.2, .6), (.26, 4), (.2, 9), (.06, 12)], 'clean', 22)
    b.lathe([(.27, 4.0), (.34, 4.02), (.34, 4.12), (.27, 4.14)], 'line_light', 22)
    for q in ([(.08, 0, 10.4), (1.7, .25, 10.9), (1.5, .3, 11.6), (.06, 0, 11.7)],):
        b.quads(q, 'galv')
        b.quads(q[::-1], 'galv')
    for a in np.linspace(0, 2*pi, 7)[:-1]:
        b.rod((.34*cos(a), .34*sin(a), .0), (.34*cos(a), .34*sin(a), .42), .025, 'galv', 6)
    return b


PIECES = {'bridge-deck': deck, 'bridge-pylon': pylon, 'bridge-pier': pier, 'ramp-curve': ramp_curve, 'footbridge-spiral': spiral, 'footbridge-span': footbridge, 'hill-escalator': escalator, 'hill-lift': lift,
          'river-channel': river(), 'river-channel-ramp': river(True), 'seafront': seafront, 'sea-mast': mast}
COARSE.update({'bridge-deck': .9, 'bridge-pylon': 1.1, 'bridge-pier': 1.5, 'footbridge-spiral': .8, 'footbridge-span': 1.1, 'hill-escalator': .9, 'hill-lift': .9, 'river-channel': .9, 'river-channel-ramp': .9, 'sea-mast': .5})
