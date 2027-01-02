"""The crusher, the lithium plant, the ponds, the ore railway and the pier. See pieces.py."""
from math import cos, pi, sin

import numpy as np

from pieces import flange, gallery, rail, wavy
from solid import Build, step, unit


def hall(b, x, y, high, kind='blue_sheet', rise=2.2, base=1.2, doors=()):
    """A steel hall with a gable roof, ridge along x, a concrete foot and a row of light sheets."""
    x0, x1 = x
    y0, y1 = y
    b.box((x0-.1, x1+.1), (y0-.1, y1+.1), (-.5, base), 'concrete')
    mid = (y0+y1)/2
    b.quads([(x0, y0, base), (x1, y0, base), (x1, y0, high), (x0, y0, high)], kind)
    b.quads([(x1, y1, base), (x0, y1, base), (x0, y1, high), (x1, y1, high)], kind)
    for s, xx in ((1, x1), (-1, x0)):
        ring = [(xx, y0, base), (xx, y1, base), (xx, y1, high), (xx, mid, high+rise), (xx, y0, high)]
        tris = np.array([(ring[0], ring[i], ring[i+1]) for i in range(1, 4)])
        b.add(tris if s > 0 else tris[:, ::-1], kind)
    e = .6
    k = rise/(mid-y0)
    for (a, za), (c, zc) in (((y0-e, high-e*k), (mid, high+rise)), ((mid, high+rise), (y1+e, high-e*k))):
        b.quads([(x0-e, a, za+.1), (x1+e, a, za+.1), (x1+e, c, zc+.1), (x0-e, c, zc+.1)], 'zinc')
        b.quads([(x0-e, a, za), (x0-e, c, zc), (x1+e, c, zc), (x1+e, a, za)], 'zinc', shade=.5)
    for a, w in zip(np.arange(x0+2, x1-3, 5), np.arange(x0+5, x1, 5)):
        b.box((a, w), (mid-.9, mid+.9), (high+rise-.2, high+rise+.8), 'steel')
    for s, yy in ((-1, y0), (1, y1)):
        b.box((x0+1, x1-1), sorted((yy, yy+s*.05)), (high-2.0, high-1.0), 'white')
    for d0, d1, top in doors:
        b.box((d0, d1), (y0-.06, y0), (0, top), 'dark')
        b.box((d0-.25, d1+.25), (y0-.14, y0), (top, top+.3), 'steel')
        for d in (d0-.2, d1):
            b.box((d, d+.2), (y0-.14, y0), (0, top), 'yellow')


def crusher():
    """The first crusher: trucks tip from the yard above, 15 m up, and a belt leaves below. 26 x 24 m. The bay is at +y."""
    b = Build(30)
    for s in (-1, 1):  # wing walls that hold the yard
        b.extrude([(-2, -1), (-2, 14), (4, 15), (12, 15), (12, -1)], *sorted((s*7, s*8)), 'concrete')
        b.extrude([(3, -1), (3, 14.6), (12, 14.6), (12, -1)], *sorted((s*8, s*13)), 'rubble')
    b.box((-7, 7), (-2, -1), (-1, 13.5), 'concrete')
    b.box((-7, 7), (10, 12), (-1, 15), 'concrete')
    b.box((-7, 7), (-1, 10), (5.5, 6.2), 'concrete')
    for (x0, y0, x1, y1) in ((-7, 10, 7, 10), (7, 10, 7, -1), (7, -1, -7, -1), (-7, -1, -7, 10)):  # the pocket
        b.quads([(x0, y0, 15 if y0 == 10 and y1 == 10 else 13.5), (x1, y1, 15 if y0 == 10 and y1 == 10 else 13.5), (x1*.4, 4.5+(y1-4.5)*.4, 8), (x0*.4, 4.5+(y0-4.5)*.4, 8)], 'bare', shade=.7)
    b.land(np.linspace(-3.4, 3.4, 12), np.linspace(1.5, 7.5, 12), lambda x, y: 9.4+1.2*np.cos(x*.4)+.5*np.sin(x*3+y*2), 'ore', smooth=False)
    b.box((-7, 7), (9.6, 10.2), (15, 15.9), 'yellow')
    hall(b, (-6, 6), (-9, -2), 11, 'blue_sheet', 1.6)
    b.box((-8, -6), (-8, -2.5), (11.5, 14.5), 'yellow')
    b.box((-8.04, -6), (-7.6, -2.9), (12.5, 14.0), 'glass')
    for y in (-8, -2.7):
        b.beam((-7.8, y, 0), (-7.8, y, 11.5), .3, 'yellow')
    # A rock breaker on its arm.
    b.tank(5.6, -1.5, 13.5, 14.6, .7, 'yellow', 16)
    b.beam((5.6, -1.5, 14.5), (4, 1.6, 18), .5, 'yellow', .6)
    b.beam((4, 1.6, 18), (1.8, 4.2, 12.4), .4, 'yellow', .5)
    b.rod((1.8, 4.2, 12.4), (1.7, 4.3, 10.6), .18, 'bare', 10)
    b.box((-1.6, 1.6), (-9.08, -9), (0, 4.0), 'dark')
    for x in (-7.5, 7.5):
        rail(b, [(x, -1.9, 14.1), (x, 4, 15)], gap=1.6)
    b.board('#c9a53a|#1d1b18|CHANCADOR PRIMARIO', (-4.5, -9.1, 7.2), (4.5, -9.1, 7.2), (-4.5, -9.1, 8.4))
    return b


def transfer_tower():
    """A tower where one belt drops its ore on the next, 9 x 9 m and 16 m high, open below and clad above."""
    b = Build(31)
    for x in (-4, 4):
        for y in (-4, 4):
            b.beam((x, y, .3), (x, y, 9), .4, 'yellow')
            b.box((x-.6, x+.6), (y-.6, y+.6), (-.5, .4), 'concrete')
    for z, v in ((.6, 4.6), (4.6, 8.8)):
        for s in (-4, 4):
            for p, q in (((-4, s, z), (4, s, v)), ((4, s, z), (-4, s, v)), ((s, -4, z), (s, 4, v)), ((s, 4, z), (s, -4, v))):
                b.beam(p, q, .15, 'yellow')
            b.beam((-4, s, v), (4, s, v), .25, 'yellow')
            b.beam((s, -4, v), (s, 4, v), .25, 'yellow')
    b.at(0, 0, 9)
    hall(b, (-4.5, 4.5), (-4.5, 4.5), 6, 'blue_sheet', 1.3, .2)
    b.at().box((4.5, 4.56), (-2, 2), (10, 13), 'dark')
    b.extrude([(-1.2, 9), (1.2, 9), (.6, 5), (-.6, 5)], -1, 1, 'bare', axis='y')
    rail(b, [(-5.5, -4.6, 9.2), (5.5, -4.6, 9.2)], gap=2)
    b.box((-5.6, 5.6), (-5.6, -4.4), (9.1, 9.2), 'steel')
    return b


def mill_shed():
    """A hall of the lithium plant, 24 x 18 m and 16 m high, with ore dust on every ledge. Put halls side by side along x."""
    b = Build(32)
    hall(b, (-12, 12), (-9, 9), 13.5, 'blue_sheet', 2.6, 1.4, ((-9, -3.5, 7.5),))
    for x in (1.5, 4.5, 7.5, 10.2):
        b.box((x-.9, x+.9), (-9.05, -9), (3.2, 5.0), 'glass')
    b.box((-.6, .5), (-9.07, -9), (0, 2.2), 'yellow')
    for x in (-11.6, -6, 0, 6, 11.6):
        b.pipe([(x, -9.18, 13.2), (x, -9.18, .1)], .09, 'steel', 8)
    b.pipe([(12.9, -4, 0), (12.9, -4, 9), (12.9, -2, 11), (12, -2, 11)], .45, 'zinc', 14)
    b.tank(13.6, 3.5, 0, 6.5, 1.5, 'white', 24)
    b.board('#d8d2c0|#8c2a22|MINERA ESTRELLA|PLANTA DE LITIO', (1, -9.1, 7.6), (10.5, -9.1, 7.6), (1, -9.1, 11.0))
    return b


def ball_mill():
    """A ball mill, 7.3 m wide and 10.8 m long, on its piers, with the gear ring and the motor."""
    b = Build(33)
    b.at(0, 0, 6.0, roll=pi/2).lathe([(1.2, -7.6), (1.2, -6.2), (3.65, -5.4), (3.65, 5.4), (1.2, 6.2), (1.2, 7.6)], 'yellow', 40)
    for x in (-5.4, 5.4):
        b.at(x, 0, 6.0, roll=pi/2).lathe([(3.65, -.15), (3.95, -.15), (3.95, .15), (3.65, .15)], 'steel', 40)
    b.at(4.4, 0, 6.0, roll=pi/2).lathe([(3.65, -.4), (4.5, -.4), (4.5, .4), (3.65, .4)], 'steel', 48)
    for i in range(48):
        a = i*2*pi/48
        b.at(4.4, 0, 6.0, turn=0, tip=a).box((-.4, .4), (-.14, .14), (4.48, 4.66), 'bare')
    for i in range(20):
        a = i*2*pi/20
        for x in np.linspace(-4.6, 3.4, 9):
            b.at(0, 0, 6.0, tip=a).box((x-.09, x+.09), (-.09, .09), (3.6, 3.74), 'iron')
    b.at()
    for s in (-1, 1):
        b.extrude([(-2.4, -.5), (2.4, -.5), (1.7, 4.6), (-1.7, 4.6)], *sorted((s*6.3, s*7.9)), 'concrete')
        b.box(sorted((s*6.3, s*7.5)), (-1.7, 1.7), (4.6, 6.0), 'steel')
    b.box((2.5, 8), (5.2, 7.6), (-.4, 2.2), 'concrete')
    b.at(6.4, 6.4, 3.3, roll=pi/2).lathe([(.01, -1.5), (1.2, -1.5), (1.2, 1.5), (.01, 1.5)], 'blue', 24)
    b.at().rod((4.0, 6.0, 3.3), (5, 6.4, 3.3), .25, 'bare', 12)
    b.pipe([(-9.8, 0, 8.4), (-8.6, 0, 7.2), (-7.4, 0, 6)], .7, 'steel', 18)
    b.box((-8, 8), (-5.6, -4.6), (3.2, 3.3), 'steel')
    rail(b, [(-8, -5.55, 3.3), (8, -5.55, 3.3)], gap=2)
    for x in (-7.8, 0, 7.8):
        b.beam((x, -5.1, 0), (x, -5.1, 3.2), .2, 'yellow')
    return b


def flotation():
    """Four flotation cells of 130 cubic metres in a falling row, with grey froth, agitators and a walkway. 28 m long."""
    b, n = Build(34), wavy(81)
    for i in range(4):
        x, z = -10.5+i*7, 2.6-i*.55
        b.at(x, 0, z).lathe([(3.05, 0), (3.05, 5.2), (3.5, 5.4), (3.5, 6.1), (3.4, 6.1), (3.4, 5.5), (3.0, 5.5)], 'yellow', 32)
        for a in np.linspace(0, 2*pi, 9)[:-1]:
            b.at(x, 0, z, turn=a).box((3.0, 3.2), (-.08, .08), (0, 5.2), 'yellow')
        b.at(x, 0, z)
        b.land(np.linspace(-3, 3, 13), np.linspace(-3, 3, 13), lambda u, v: np.where(np.hypot(u, v) < 3.05, 5.6+.18*n(u/6, v/6), 5.3), 'tailings', shade=.75)
        b.box((-.5, .5), (-.5, .5), (6.5, 8.1), 'blue')
        b.rod((0, 0, 5.3), (0, 0, 6.6), .16, 'bare', 10)
        b.beam((-3.6, 0, 6.5), (3.6, 0, 6.5), .3, 'steel', .4)
        for a in np.linspace(0, 2*pi, 7)[:-1]:
            b.beam((2.7*cos(a), 2.7*sin(a), 0), (2.7*cos(a), 2.7*sin(a), -z), .3, 'steel')
        b.at()
        b.box((x-3.5, x+3.5), (3.6, 4.8), (z+5.9, z+6.0), 'steel')
        rail(b, [(x-3.5, 4.75, z+6), (x+3.5, 4.75, z+6)], gap=1.8)
        for q in (x-3, x+3):
            b.beam((q, 4.6, 0), (q, 4.6, z+5.9), .2, 'yellow')
        if i < 3:
            b.pipe([(x+2.9, 0, z+.9), (x+4.1, 0, z+.5)], .5, 'steel', 14)
    b.box((-14.5, 14.5), (-4, 5.2), (-.4, .1), 'concrete')
    b.pipe([(-14, -3.7, 1.2), (14, -3.7, 1.0)], .3, 'dark', 12)
    return b


def thickener():
    """A thickener, 40 m wide: a low round tank on legs with a bridge to the drive in its middle and pale green water."""
    b = Build(35)
    b.lathe([(20, .9), (20, 4.4), (20.3, 4.4), (20.3, 4.55), (19.7, 4.55), (19.7, 3.9)], 'steel', 72)
    b.lathe([(19.7, 3.95), (.01, 3.95)], 'murky', 72)
    b.lathe([(19.2, 4.05), (18.9, 4.3), (18.8, 4.3), (18.8, 3.9)], 'bare', 72)
    b.lathe([(2.0, .4), (20, .9)][::1], 'concrete', 48)
    for a in np.linspace(0, 2*pi, 25)[:-1]:
        b.at(0, 0, 0, turn=a).box((19.6, 20.1), (-.22, .22), (-.5, 1.0), 'concrete')
        b.box((20.0, 20.25), (-.12, .12), (.9, 4.4), 'steel')
    b.at().lathe([(2.6, 3.9), (2.6, 6.1)], 'yellow', 28)
    b.lathe([(1.1, 5.0), (1.1, 7.6), (.01, 7.7)], 'blue', 20)
    for s in (-1, 1):
        for z in (5.2, 6.6):
            b.beam((0, s*.9, z), (21.5, s*.9, z), .18, 'yellow')
        for i, x in enumerate(np.arange(0, 21, 2.)):
            b.beam((x, s*.9, 5.2+1.4*(i % 2)), (min(x+2, 21.5), s*.9, 6.6-1.4*(i % 2)), .1, 'yellow')
            b.beam((x, s*.9, 5.2), (x, s*.9, 6.6), .1, 'yellow')
    b.box((0, 21.5), (-.85, .85), (5.25, 5.32), 'steel')
    for s in (-1, 1):
        b.beam((21.4, s*.9, 0), (21.4, s*.9, 5.2), .3, 'yellow')
    for i in range(14):
        b.box((21.5+i*.28, 21.8+i*.28), (-.7, .7), (5.0-i*.36, 5.05-i*.36), 'steel')
    b.pipe([(21, .4, 5.0), (2.4, .4, 5.0)], .3, 'dark', 12)
    return b


def cone_tank():
    """A small yellow tank with a cone below, 3 m wide and 8 m high, rusted from the top down."""
    b = Build(36)
    b.lathe([(.18, 1.6), (1.5, 3.9), (1.5, 7.6), (1.55, 7.6), (1.55, 7.75), (.25, 8.1), (.25, 8.3), (.01, 8.3)], 'yellow', 28)
    for a in np.linspace(pi/4, 2*pi+pi/4, 5)[:-1]:
        c, s = 1.45*cos(a), 1.45*sin(a)
        b.beam((c, s, 0), (c, s, 4.6), .18, 'steel')
        b.box((c-.3, c+.3), (s-.3, s+.3), (-.4, .12), 'concrete')
        d, e = 1.45*cos(a+pi/2), 1.45*sin(a+pi/2)
        b.beam((c, s, .3), (d, e, 3.4), .07, 'steel')
        b.beam((c, s, 3.5), (d, e, 3.5), .1, 'steel')
    b.pipe([(0, 0, 1.7), (0, 0, .7), (.5, 0, .45), (2.4, 0, .45)], .15, 'steel', 12)
    b.at(0, 0, 1.25).lathe([(.15, -.12), (.3, -.12), (.3, .12), (.15, .12)], 'blue', 14)
    b.at()
    for q in (-.2, .2):
        b.beam((q, -1.62, .2), (q, -1.62, 8.3), .05, 'steel')
    for z in np.arange(.5, 8.2, .32):
        b.beam((-.2, -1.62, z), (.2, -1.62, z), .03, 'steel')
    return b


def autoclave():
    """A pressure vessel that cooks the lithium out of the ore: 4 m wide and 18 m long, with saddles, valves and hot pipes."""
    b = Build(37)
    dome = [(2*cos(a), 9+1.1*sin(a)) for a in np.linspace(0, pi/2-.01, 7)]
    b.at(0, 0, 3.4, roll=pi/2).lathe([(r, -h) for r, h in dome[::-1]]+dome, 'oxide', 36)
    for x in (-9, -4.5, 0, 4.5, 9):
        b.at(x, 0, 3.4, roll=pi/2).lathe([(2, -.12), (2.14, -.12), (2.14, .12), (2, .12)], 'steel', 36)
    b.at()
    for x in (-6.5, 6.5):
        b.box((x-.35, x+.35), (-1.8, 1.8), (.3, 1.75), 'steel')
        for s in (-1, 1):
            b.extrude([(s*.9, 1.7), (s*1.8, 1.7), (s*1.8, 2.7)], x-.35, x+.35, 'steel')
        b.box((x-.8, x+.8), (-2.4, 2.4), (-.5, .35), 'concrete')
    for x in (-7, -3, 1, 5):
        b.at(x, 0, 5.35).lathe([(.35, 0), (.35, .7), (.55, .7), (.55, .9), (.01, .9)], 'steel', 16)
        b.at(x, 0, 6.3).lathe([(.25, -.1), (.25, .8), (.01, .8)], 'blue', 14)
    b.at()
    b.pipe([(-7.6, 1.2, 7.4), (7.6, 1.2, 7.4)], .28, 'zinc', 14)
    for x in (-7, -3, 1, 5):
        b.pipe([(x, 0, 6.9), (x, .5, 7.3), (x, 1.2, 7.4)], .14, 'zinc', 10)
    b.pipe([(-10.0, 0, 3.4), (-11.2, 0, 3.4), (-11.6, 0, 3.0), (-11.6, 0, .3)], .35, 'oxide', 16)
    flange(b, -10.7, 0, 3.4, .35)
    b.box((-8.5, 8.5), (-2.6, -1.4), (5.6, 5.7), 'steel')
    rail(b, [(-8.5, -2.55, 5.7), (8.5, -2.55, 5.7)], gap=1.9)
    for x in (-8.2, 0, 8.2):
        b.beam((x, -2.5, 0), (x, -2.5, 5.6), .2, 'yellow')
    b.board('#c9a53a|#1d1b18|AUTOCLAVE 3|PELIGRO: PRESIÓN', (-2.2, -2.05, 3.0), (2.2, -2.05, 3.0), (-2.2, -2.05, 4.1))
    return b


def basin(b, water, wall, wide, deep, seed, rim=2.2):
    """A pond with straight sides: bank, lined slope and water."""
    n = wavy(seed)
    hx, hy = wide/2, deep/2
    t = np.array([0, .8, rim-.8, rim, rim+2.6])  # out from the edge of the piece
    z = np.array([0, .9, 1.0, .95, -.35])
    for (a, u), (c, v) in zip(zip(t, z), zip(t[1:], z[1:])):
        kind = wall if a >= rim-.01 else 'dirt'
        ring = lambda q, h: [(-hx+q, -hy+q, h), (hx-q, -hy+q, h), (hx-q, hy-q, h), (-hx+q, hy-q, h)]
        r, s = ring(a, u), ring(c, v)
        for i in range(4):
            j = (i+1) % 4
            b.quads([r[i], r[j], s[j], s[i]], kind)
    k = rim+2.1
    b.quads([(-hx+k, -hy+k, -.02), (hx-k, -hy+k, -.02), (hx-k, hy-k, -.02), (-hx+k, hy-k, -.02)], water)
    return n


def lined_pond():
    """A process pond, 36 x 24 m, with black liner, dark water, a pump and a ladder of tyres."""
    b = Build(38)
    n = basin(b, 'deep', 'liner', 36, 24, 82)
    for x in np.arange(-14, 15, 3.5):
        for s in (-1, 1):
            b.rocks([(x+b.rng.normal(0, .4), s*(12-2.0), 1.0, .45)], 'rubble')
    b.at(12, -9.6, 1.0).box((-1.0, 1.0), (-.6, .6), (0, .9), 'blue')
    b.at().pipe([(12, -9.0, 1.5), (12, -7.6, .6), (12, -6.6, -.3)], .12, 'dark', 10)
    b.pipe([(12, -10.1, 1.5), (12, -11.2, 1.1), (12, -12.2, .2)], .12, 'dark', 10)
    for i in range(5):
        b.at(-6, -9.7+i*.5, .95-i*.27, tip=-.5).lathe([(.25, -.08), (.38, -.08), (.38, .08), (.25, .08)], 'tyre', 14)
    b.at()
    for x in (-8, 8):
        for q in (-.9, .9):
            b.beam((x+q, -11.6, .3), (x+q, -11.6, 2.1), .06, 'steel')
    b.board('#c9a53a|#1d1b18|PELIGRO|AGUAS TÓXICAS', (-9.1, -11.66, 1.3), (-6.9, -11.66, 1.3), (-9.1, -11.66, 2.1))
    return b


def leach_strip():
    """A strip of a leach heap, 48 x 24 m and 8 m high, with one wet half and one resting half, hoses and a lined ditch in front."""
    b, n, m = Build(39), wavy(83), wavy(84)
    def high(x, y):
        return np.clip((y+12)*.8, 0, 8)+.3*(n(x/48*3, y/24)-.5)*(y > -11.9)
    xs = np.linspace(-24, 24, 61)
    b.land(xs, np.linspace(-12, -2, 15), high, 'ore', shade=lambda x, y: .95+.3*(n(x/48*6, .3)-.5), smooth=False)
    for x0, x1, kind in ((-24, 0, 'wet_ore'), (0, 24, 'ore')):
        b.land(np.linspace(x0, x1, 31), np.linspace(-2, 12, 17), lambda x, y: 8+.12*np.sin(y*2*pi/1.75)+.15*(m(x/48*4, y/24)-.5), kind, shade=lambda x, y: .9+.25*m(x/48*4, y/24))
    for y in np.arange(-1.3, 12, 1.0):
        b.pipe([(x, y+.06*sin(x), 8.2) for x in np.linspace(-23.5, -.5, 7)], .025, 'dark', 4, ends=False)
    b.pipe([(-.3, -1.5, 8.3), (-.3, 12, 8.3)], .12, 'dark', 8)
    b.land(xs[::4], np.linspace(-15, -12, 9), lambda x, y: -.9*np.clip(1-abs(y+13.5)/1.3, 0, 1)**.7+.1*(abs(y+13.5) > 1.2), 'liner')
    b.quads([(-24, -14.0, -.6), (24, -14.0, -.6), (24, -13.0, -.6), (-24, -13.0, -.6)], 'murky')
    return b


def brine_pond():
    """A lithium brine pond, 48 x 32 m, with turquoise water, a thick crust of salt on its rim and salt heaps on the bank. Change the colour from pond to pond."""
    b = Build(40)
    n = basin(b, 'sea', 'salt', 48, 32, 85)
    hx, hy, k = 24, 16, 3.9
    rng = b.rng
    spots = []
    for _ in range(150):  # lumps along the water line
        if rng.random() < .6:
            spots.append((rng.uniform(-hx+k, hx-k), rng.choice((-1, 1))*(hy-k+rng.normal(0, .25)), .0, rng.uniform(.25, .9)))
        else:
            spots.append((rng.choice((-1, 1))*(hx-k+rng.normal(0, .25)), rng.uniform(-hy+k, hy-k), .0, rng.uniform(.25, .9)))
    b.rocks(spots, 'salt', .4)
    for x in np.arange(-20, 21, 5.):
        b.at(x, hy-1.3, .95).lathe([(1.3, 0), (.75, .5), (.02, .95)], 'salt', 9)
    b.at()
    b.pipe([(-24, -hy+1.2, 1.15), (24, -hy+1.2, 1.15)], .18, 'dark', 10, ends=False)
    return b


def track():
    """12 m of single track on its gravel bank, 1.435 m wide, half under sand."""
    b, n = Build(41), wavy(86)
    b.land(np.linspace(-6, 6, 25), np.linspace(-2.6, 2.6, 19), lambda x, y: .45*np.clip((2.5-abs(y))/1.0, 0, 1)+.06*(n(x/12, y/5)-.5)*(abs(y) < 2.3), 'rubble', shade=lambda x, y: 1.05-.25*np.exp(-(abs(y)-.75)**2/.1))
    for x in np.arange(-5.7, 6, .6):
        b.box((x-.12, x+.12), (-1.25, 1.25), (.34, .5), 'wood')
    for s in (-1, 1):
        y = s*.755
        b.box((-6, 6), (y-.07, y+.07), (.5, .52), 'iron')
        b.box((-6, 6), (y-.015, y+.015), (.52, .63), 'iron')
        b.box((-6, 6), (y-.036, y+.036), (.63, .67), 'bare')
    return b


def bogie(b, x):
    """Two axles on the rails, with their tops at 0.67 m."""
    for y in (-.755, .755):
        b.box((x-1.35, x+1.35), sorted((y*1.25, y*1.4)), (1.0, 1.4), 'iron')
    b.box((x-.35, x+.35), (-1.0, 1.0), (1.1, 1.5), 'iron')
    for q in (-.9, .9):
        b.at().rod((x+q, -.9, 1.13), (x+q, .9, 1.13), .08, 'iron', 8)
        for s in (-1, 1):
            b.at(x+q, s*.755, 1.13, tip=-s*pi/2).lathe([(.5, -.07), (.46, -.02), (.46, .06), (.12, .05), (.01, .08)], 'bare', 20)
    b.at()


def under(b, length):
    b.box((-length/2, length/2), (-.35, .35), (1.45, 1.75), 'iron')
    for s in (-1, 1):
        b.rod((s*length/2, 0, 1.6), (s*(length/2+.5), 0, 1.6), .09, 'bare', 8)
        b.box(sorted((s*(length/2+.35), s*(length/2+.6))), (-.16, .16), (1.42, 1.78), 'iron')
        bogie(b, s*(length/2-1.9))


def ore_wagon():
    """An ore wagon, 11 m long, for the track of 1.435 m. The rails are at z = 0.67, as on `mine-track`."""
    b = Build(42)
    under(b, 11)
    top, low = 3.6, 1.75
    for s in (-1, 1):
        b.quads([(-5.4*s, -s*1.1, low), (5.4*s, -s*1.1, low), (5.4*s, -s*1.45, top), (-5.4*s, -s*1.45, top)], 'oxide')
        b.quads([(-5.4*s, -s*1.05, low), (-5.4*s, -s*1.4, top), (5.4*s, -s*1.4, top), (5.4*s, -s*1.05, low)], 'bare')
        b.quads([(s*4.9, -s*1.1, low), (s*4.9, s*1.1, low), (s*5.4, s*1.45, top), (s*5.4, -s*1.45, top)], 'oxide')
        for x in np.linspace(-5.1, 5.1, 9):
            b.beam((x, s*1.14, low), (x, s*1.5, top), .1, 'oxide', .14)
        b.beam((-5.45, s*1.47, top), (5.45, s*1.47, top), .14, 'oxide')
        b.beam((s*5.4, -1.5, top), (s*5.4, 1.5, top), .14, 'oxide')
    n = wavy(87)
    b.land(np.linspace(-5.2, 5.2, 27), np.linspace(-1.38, 1.38, 9), lambda x, y: 3.25+.75*np.cos(y*1.0)*(.75+.5*n(x/10, y/6))-.45+.0*x, 'ore', smooth=False)
    b.board('#6f4034|#cfc3a8|F.C. LAS FLORES  0417', (-2.6, -1.42, 2.55), (2.6, -1.42, 2.55), (-2.6, -1.5, 3.0))
    return b


def tank_wagon():
    """A tank wagon for acid, 11.5 m long, brown with dark runs under the lid."""
    b = Build(43)
    under(b, 11.5)
    dome = [(1.35*cos(a), 5.1+.45*sin(a)) for a in np.linspace(0, pi/2-.01, 6)]
    b.at(0, 0, 3.15, roll=pi/2).lathe([(r, -h) for r, h in dome[::-1]]+dome, 'oxide', 28)
    b.at(0, 0, 4.4).lathe([(.55, 0), (.55, .4), (.65, .4), (.65, .5), (.01, .55)], 'iron', 18)
    b.at()
    for s in (-1, 1):
        b.box((-5.3, 5.3), sorted((s*1.0, s*1.3)), (1.7, 1.85), 'iron')
        b.box(sorted((s*3.6, s*4.0)), (-1.1, 1.1), (1.75, 2.3), 'iron')
        rail(b, [(-1.3, s*.75, 4.45), (1.3, s*.75, 4.45)], 'steel', .8, 1.3)
        for q in (-.25, .25):
            b.beam((q, s*1.45, 1.8), (q, s*.8, 4.5), .05, 'steel')
        for z in np.linspace(2.0, 4.3, 8):
            y = s*(1.45-.65*(z-1.8)/2.7)
            b.beam((-.25, y, z), (.25, y, z), .03, 'steel')
    b.board('#d9d2c0|#8c2a22|ÁCIDO SULFÚRICO|PELIGRO', (-4.4, -1.38, 2.75), (-1.8, -1.38, 2.75), (-4.4, -1.38, 3.55))
    return b


def truss_bridge():
    """A rusted railway truss, 30 m long with a curved top, one track wide, on two pale piers. The rails are 7 m above the ground."""
    b = Build(44)
    xs = np.linspace(-15, 15, 9)
    top = 6.2+6.2*np.cos(xs/15*pi/2*.82)
    low = 6.2
    for s in (-1, 1):
        y = s*2.5
        b.beam((-15, y, low), (15, y, low), .4, 'iron', .5)
        for i in range(1, 8):
            b.beam((xs[i], y, low), (xs[i], y, top[i]), .25, 'iron')
        for i in range(1, 7):
            b.beam((xs[i], y, top[i]), (xs[i+1], y, top[i+1]), .38, 'iron', .45)
            b.beam((xs[i], y, low if i >= 4 else top[i]), (xs[i+1], y, top[i+1] if i >= 4 else low), .18, 'iron')
        b.beam((-15, y, low), (xs[1], y, top[1]), .38, 'iron')
        b.beam((15, y, low), (xs[7], y, top[7]), .38, 'iron')
        b.extrude([(-3.4, -1), (3.4, -1), (3.0, 5.9), (-3.0, 5.9)], *sorted((s*15.6, s*13.9)), 'masonry')
    for x in xs:
        b.beam((x, -2.5, low), (x, 2.5, low), .35, 'iron', .5)
    for i in range(1, 8):
        b.beam((xs[i], -2.5, top[i]), (xs[i], 2.5, top[i]), .22, 'iron')
    for y in (-.8, .8):
        b.beam((-15, y, low+.1), (15, y, low+.1), .25, 'iron', .4)
    for x in np.arange(-14.8, 15, .6):
        b.box((x-.12, x+.12), (-1.5, 1.5), (low+.3, low+.48), 'wood')
    for y in (-.755, .755):
        b.box((-15, 15), (y-.036, y+.036), (low+.48, low+.65), 'iron')
    return b


def viaduct():
    """24 m of a high viaduct: a steel deck for one track on a lattice tower 40 m high. Sink the foot in the ground where the valley rises."""
    b = Build(45)
    high = 40.
    at = lambda sx, sy, z: np.array([sx*(4.2-2.4*z/high), sy*(5.6-3.9*z/high), z])
    levels = [0, 9, 17, 24.5, 31, 36, high]
    for sx in (-1, 1):
        for sy in (-1, 1):
            b.beam(at(sx, sy, 0), at(sx, sy, high), .5, 'iron')
            c = at(sx, sy, 0)
            b.box((c[0]-1.1, c[0]+1.1), (c[1]-1.1, c[1]+1.1), (-1.5, .8), 'masonry')
    for z, w in zip(levels, levels[1:]):
        for s in (-1, 1):
            for p, q in ((at(-1, s, z), at(1, s, w)), (at(1, s, z), at(-1, s, w)), (at(s, -1, z), at(s, 1, w)), (at(s, 1, z), at(s, -1, w))):
                b.beam(p, q, .2, 'iron')
            b.beam(at(-1, s, w), at(1, s, w), .28, 'iron')
            b.beam(at(s, -1, w), at(s, 1, w), .28, 'iron')
    for s in (-1, 1):
        for z in (high+.2, high+2.2):
            b.beam((-12, s*1.3, z), (12, s*1.3, z), .35, 'iron')
        for i, x in enumerate(np.arange(-12, 12, 2.)):
            b.beam((x, s*1.3, high+.2+2*(i % 2)), (x+2, s*1.3, high+2.2-2*(i % 2)), .15, 'iron')
        rail(b, [(-12, s*2.1, high+2.5), (12, s*2.1, high+2.5)], 'iron', 1.1, 3)
    for x in np.arange(-11.7, 12, .6):
        b.box((x-.12, x+.12), (-2.15 if round(x*10) % 30 == 3 else -1.4, 1.4), (high+2.35, high+2.53), 'wood')
    for s in (-1, 1):
        b.box((-12, 12), sorted((s*1.5, s*2.1)), (high+2.42, high+2.5), 'wood')
    for y in (-.755, .755):
        b.box((-12, 12), (y-.036, y+.036), (high+2.53, high+2.7), 'iron')
    return b


def ship_loader():
    """The end of the ore pier: a tower with a boom that reaches 30 m over the ship, and 24 m of pier with the covered belt. The water is at z = 0."""
    b = Build(46)
    for x in np.arange(-10, 13, 7.3):
        for y in (-4, 0, 4):
            b.at().pipe([(x, y, -8), (x, y, 5)], .45, 'iron', 14)
            b.at(x, y, 0).lathe([(.47, -.6), (.53, -.2), (.53, .9), (.47, 1.1)], 'dark', 14)
        b.at().beam((x, -5, 5.2), (x, 5, 5.2), .9, 'concrete')
    b.box((-12, 14), (-5.2, 5.2), (5.6, 6.2), 'concrete')
    for y in (-5.1, 5.1):
        rail(b, [(-12, y, 6.2), (14, y, 6.2)], gap=2)
    b.at(-6, 2.6, 9.2)
    gallery(b, -6, 6)
    b.at()
    for x in (-11, -5, 0):
        for y in (.8, 4.4):
            b.beam((x, y, 6.2), (x, y, 9.2), .25, 'yellow')
    for x in (3, 11):
        for y in (-3.6, 3.6):
            b.beam((x, y, 6.2), (7+(x-7)*.55, y*.7, 24), .5, 'yellow')
    for z, v in ((6.5, 12), (12, 18), (18, 23.6)):
        f = lambda q: (1-.45*(q-6.2)/17.8, 1-.3*(q-6.2)/17.8)
        (a, c), (d, e) = f(z), f(v)
        for s in (-1, 1):
            b.beam((7-4*a, s*3.6*c, z), (7+4*d, s*3.6*e, v), .22, 'yellow')
            b.beam((7+s*4*a, -3.6*c, z), (7+s*4*d, 3.6*e, v), .22, 'yellow')
            b.beam((7-4*d, s*3.6*e, v), (7+4*d, s*3.6*e, v), .3, 'yellow')
            b.beam((7+s*4*d, -3.6*e, v), (7+s*4*d, 3.6*e, v), .3, 'yellow')
    b.box((3.8, 10.2), (-3, 3), (14, 18), 'blue')
    b.box((10.2, 10.26), (-2.4, 2.4), (15.2, 17.2), 'glass')
    b.box((5.5, 8.5), (-2.6, 2.6), (24, 25), 'yellow')
    root, tip = np.array([7, 0, 13.]), np.array([7, -38, 20.])
    for s in (-1, 1):
        for z in (0, 2.2):
            b.beam(root+(s*1.3, 0, z), tip+(s*1.0, 0, z*.7), .28, 'yellow')
        for i in range(18):
            p, q = (root+(tip-root)*k/18 for k in (i, i+1))
            b.beam(p+(s*1.3, 0, 2.2*(i % 2)), q+(s*1.3, 0, 2.2*(1-i % 2)), .12, 'yellow')
    for i in range(0, 19, 2):
        p = root+(tip-root)*i/18
        b.beam(p-(1.3, 0, 0), p+(1.3, 0, 0), .16, 'yellow')
    b.quads([root+(-.9, 0, .5), tip+(-.9, 0, .5), tip+(.9, 0, .5), root+(.9, 0, .5)], 'belt')
    b.quads([root+(-.9, 0, .5), root+(.9, 0, .5), tip+(.9, 0, .5), tip+(-.9, 0, .5)], 'belt')
    for s in (-1, 1):
        b.pipe([(7+s*1.2, 0, 24.8), root+(tip-root)*.55+(s*1.2, 0, 2)], .07, 'dark', 6)
        b.pipe([(7+s*1.2, 0, 24.8), tip+(s*1.0, 0, 1.6)], .07, 'dark', 6)
    b.at(*(tip-(0, 0, 9))).lathe([(.55, 0), (.55, 8.6), (1.1, 9.3)], 'bare', 16)
    b.at(7, 0, 25).lathe([(.15, 0), (.15, .4), (.01, .4)], 'red', 10)
    b.at()
    return b


PIECES = {'primary-crusher': crusher, 'transfer-tower': transfer_tower, 'mill-shed': mill_shed, 'ball-mill': ball_mill, 'flotation-row': flotation, 'thickener': thickener,
          'cone-tank': cone_tank, 'autoclave': autoclave, 'lined-pond': lined_pond, 'leach-strip': leach_strip, 'brine-pond': brine_pond, 'mine-track': track,
          'ore-wagon': ore_wagon, 'tank-wagon': tank_wagon, 'truss-bridge': truss_bridge, 'viaduct-tower': viaduct, 'ship-loader': ship_loader}
