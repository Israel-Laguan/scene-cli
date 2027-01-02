"""The cable car: a hall, its open end with the wheel, a tower, the cables and a cabin. The line runs along x.

The two cables are 6.4 m apart, at y = -3.2 and 3.2. In the station they hang at ROPE_IN, on a tower at ROPE.
"""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, Build, rail

ROPE, ROPE_IN, FLOOR, SIDE = 24.6, 10.5, 5.0, 3.2


def fins(b, x0, x1, y, z0, z1, gap=.5, kind='galv', out=-1):
    """Upright louvres along a wall, with rails behind."""
    for z in (z0+.1, (z0+z1)/2, z1-.1):
        b.beam((x0, y, z), (x1, y, z), .1, 'galv')
    for x in np.arange(x0+gap/2, x1, gap):
        b.at(x, y+out*.17, 0, turn=.5*out).box((-.025, .025), (-.17, .17), (z0, z1), kind)
    b.at()


def shell(b, x0, x1, half=9., eave=13., top=15.2, kind='zinc'):
    """The folded roof of the upper hall: a low ridge, deep eaves, and a clear strip along the top."""
    for s in (-1, 1):
        a, c, d = (s*(half+1.6), eave-.5), (s*3.0, top), (s*1.0, top+.25)
        for (y0, z0), (y1, z1), k in ((a, c, kind), (c, d, 'glass')):
            q = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)]
            b.quads(q if s < 0 else q[::-1], k)
            b.quads([tuple(np.array(p)-(0, 0, .22)) for p in (q[::-1] if s < 0 else q)], 'ceiling', shade=.8)
        q = [(x0, a[0], a[1]-.3), (x1, a[0], a[1]-.3), (x1, a[0], a[1]+.05), (x0, a[0], a[1]+.05)]
        b.quads(q if s < 0 else q[::-1], 'orange_paint')
    b.quads([(x0, -1, top+.25), (x1, -1, top+.25), (x1, 1, top+.25), (x0, 1, top+.25)], kind)
    b.quads([(x0, 1, top+.05), (x1, 1, top+.05), (x1, -1, top+.05), (x0, -1, top+.05)], 'ceiling', shade=.8)


def frames(b, xs, half=9., eave=13., top=15.2):
    """Steel frames that carry the roof, with slanted legs outside."""
    for x in xs:
        for s in (-1, 1):
            b.beam((x, s*(half-.3), FLOOR), (x, s*(half-.3), eave-.4), .28, 'galv')
            b.beam((x, s*(half-.3), eave-.5), (x, s*3.0, top-.4), .3, 'galv', .45)
            b.beam((x, s*(half-.3), eave-2.8), (x, s*(half-3.2), eave+.35), .16, 'galv')
        b.beam((x, -3.1, top-.4), (x, 3.1, top-.4), .3, 'galv', .45)


def guide(b, x0, x1):
    """The ring beams that carry the cables through a station, with their rows of tyres."""
    for s in (-1, 1):
        b.beam((x0, s*SIDE, ROPE_IN+1.3), (x1, s*SIDE, ROPE_IN+1.3), .3, 'galv', .5)
        b.pipe([(x0, s*SIDE, ROPE_IN), (x1, s*SIDE, ROPE_IN)], .035, 'rubber', 6, ends=False)
        for x in np.arange(x0+.5, x1, 1.):
            b.at().beam((x, s*SIDE, ROPE_IN+.45), (x, s*SIDE, ROPE_IN+1.1), .09, 'galv')
            b.at(x, s*(SIDE+.2), ROPE_IN+.36, tip=pi/2).lathe([(.1, -.09), (.26, -.09), (.26, .09), (.1, .09)], 'rubber', 14)
        b.at()
        for x in np.arange(x0+1.5, x1, 3.):
            b.beam((x, s*SIDE, ROPE_IN+1.5), (x, s*SIDE, 14.3), .12, 'galv')


def deck(b, x0, x1):
    """The platform at 5 m with two grooves where cabins pass, and yellow warning strips."""
    b.box((x0+.01, x1-.01), (-8.8, 8.8), (FLOOR-.5, FLOOR-.12), 'boards')
    for y0, y1 in ((-8.8, -4.3), (-2.1, 2.1), (4.3, 8.8)):
        b.box((x0, x1), (y0, y1), (FLOOR-.12, FLOOR), 'pavers')
    for y in (-4.55, -1.85, 1.85, 4.55):
        b.box((x0, x1), (y-.15, y+.15), (FLOOR, FLOOR+.012), 'yellow_line')


def station_hall():
    """The hall of a cable car station, 18 x 18 m: a raw concrete base with an orange entrance at street level, a stair, and the platform above. The end with the wheel goes on +x."""
    b = Build(101)
    deck(b, -9, 9)
    frames(b, (-8.8, -4.4, 0, 4.4, 8.8))
    shell(b, -9, 9)
    guide(b, -6, 9)
    # Base: closed at the back, open in front under the platform.
    b.box((-9, 9), (8.6, 9), (-.5, FLOOR-.5), 'boards')
    b.box((-9, -8.6), (-8.6, 8.6), (-.5, FLOOR-.5), 'boards')
    b.box((8.6, 9), (-8.6, 8.6), (-.5, FLOOR-.5), 'boards')
    b.box((-9, -3.2), (-9, -8.6), (-.5, FLOOR-.5), 'boards')
    b.box((3.2, 9), (-9, -8.6), (-.5, FLOOR-.5), 'boards')
    b.box((-8.9, 8.9), (-8.9, 8.9), (-.1, CURB), 'concrete')
    # Entrance: a bent orange sheet that reaches over the sidewalk.
    for x in (-3.4, 3.15):
        b.box((x, x+.25), (-11.4, -8.6), (CURB, 3.9), 'orange_paint')
    b.box((-3.4, 3.4), (-11.4, -8.6), (3.7, 4.0), 'orange_paint')
    b.box((-3.1, 3.1), (-11.3, -8.7), (3.66, 3.7), 'ceiling')
    for x in (-2, 0, 2):
        b.box((x-.6, x+.6), (-10.2, -10.0), (3.62, 3.66), 'line_light')
    b.board('#c96f2a|#f3eee0|ESTACIÓN MIRADOR', (-3.2, -11.42, 3.73), (3.2, -11.42, 3.73), (-3.2, -11.42, 3.97))
    b.board('#8f8a80|#2b2926|TELEFÉRICO|DE LAS FLORES', (4.0, -9.02, 2.5), (8.4, -9.02, 2.5), (4.0, -9.02, 4.1))
    for x in np.linspace(-2.4, 2.4, 6):  # turnstiles and the ticket room
        b.box((x-.12, x+.12), (-7.6, -6.4), (CURB, 1.15), 'galv')
        b.beam((x, -7, .95), (x+.5, -7, .95), .05, 'steel')
    b.box((-8.5, -4.6), (-8.4, -4.5), (CURB, 3.2), 'teal')
    b.box((-4.58, -4.54), (-7.4, -5.4), (1.1, 2.2), 'glass')
    b.box((5, 8.4), (-8.63, -8.58), (.9, 2.1), 'glass')
    # Stair from the gates up to the platform.
    n = 28
    for i in range(n):
        b.box((-2.4, 2.4), (-4.2+i*.3, -3.88+i*.3), (CURB, CURB+(FLOOR-CURB)*(i+1)/n), 'concrete')
    for s in (-1, 1):
        for q in (.5, 1.0):
            b.beam((s*2.45, -4.2, CURB+q), (s*2.45, 4.2, FLOOR+q), .05, 'galv')
    # Upper sides: louvres, a red window box, and rails at the open stair.
    for s in (-1, 1):
        b.box((-9, 9), sorted((s*8.85, s*9.0)), (FLOOR-.5, FLOOR+1.1), 'boards')
        fins(b, -9, 9, s*8.9, FLOOR+1.1, 12.3, .45, 'galv', s)
    b.box((3.6, 7.2), (-10.4, -8.8), (FLOOR+1.0, FLOOR+4.0), 'red')
    b.box((3.85, 6.95), (-10.43, -10.38), (FLOOR+1.25, FLOOR+3.75), 'glass')
    b.quads([(-9, 9, FLOOR-.5), (-9, -9, FLOOR-.5), (-9, -9, 12.5), (-9, 9, 12.5)], 'boards')
    b.quads([(-8.98, -9, FLOOR), (-8.98, 9, FLOOR), (-8.98, 9, 12.5), (-8.98, -9, 12.5)], 'boards')
    for s in (-1, 1):
        q = [(-9, 0, 12.5), (-9, s*9, 12.5), (-9, s*3, 15.0), (-9, 0, 15.0)]
        b.quads(q if s < 0 else q[::-1], 'glass')
        b.quads(q[::-1] if s < 0 else q, 'glass')
    b.board('#948f85|#2b2926|M', (-5.5, 9.02, 9.5), (-8.5, 9.02, 9.5), (-5.5, 9.02, 12))
    bench_at = [(-7, 6.6), (-3, 6.6), (4, 6.6), (4, -6.6)]
    for x, y in bench_at:
        b.box((x-.9, x+.9), (y-.25, y+.25), (FLOOR+.4, FLOOR+.47), 'seat')
        b.box((x-.1, x+.1), (y-.18, y+.18), (FLOOR, FLOOR+.4), 'galv')
    return b


def station_end():
    """The open end of the station, 15 x 18 m: the wheel that turns the cable, the last tyres, and the mouth where cabins leave. It joins the hall at -x."""
    b = Build(102)
    deck(b, -7.5, 5.5)
    frames(b, (-3.4, .6, 4.8))
    shell(b, -7.5, 7.5)
    guide(b, -7.5, 7.5)
    b.at(-4.2, 0, ROPE_IN+.15)
    b.lathe([(2.95, -.16), (3.25, -.16), (3.2, 0), (3.25, .16), (2.95, .16)], 'galv', 48)
    b.lathe([(.01, .5), (.6, .5), (.6, -.3), (.01, -.3)][::-1], 'steel', 20)
    for a in np.linspace(0, 2*pi, 9)[:-1]:
        b.beam((.5*cos(a), .5*sin(a), 0), (3.0*cos(a), 3.0*sin(a), 0), .2, 'galv', .28)
    b.at()
    b.box((-5.4, -3.0), (-1.1, 1.1), (ROPE_IN+.8, ROPE_IN+2.2), 'teal')
    b.beam((-7.4, 0, ROPE_IN+2.5), (4.8, 0, ROPE_IN+2.5), .4, 'galv', .6)
    for x in (-6, -2.2, 2.5):
        b.beam((x, 0, FLOOR), (x, 0, ROPE_IN+2.3), .45, 'boards')
    # Base with a deep gap for the street that may pass below.
    for x in (-6.9, 4.9):
        for y in (-7, 0, 7):
            b.box((x-.45, x+.45), (y-.7, y+.7), (-.6, FLOOR-.5), 'boards')
    for s in (-1, 1):
        b.box((-7.5, 5.5), sorted((s*8.85, s*9.0)), (FLOOR-.5, FLOOR+1.1), 'boards')
        fins(b, -7.5, 3.5, s*8.9, FLOOR+1.1, 12.3, .45, 'galv', s)
    for y0, y1 in ((-9, -4.4), (-2.0, 2.0), (4.4, 9)):
        rail(b, [(5.4, y0, FLOOR), (5.4, y1, FLOOR)], 'galv', 1.1, 1.5)
        b.box((5.46, 5.5), (y0, y1), (FLOOR-.5, FLOOR), 'yellow_line')
    for s in (-1, 1):  # the net below the cabins
        b.box((5.5, 8.6), sorted((s*2.1, s*4.3)), (FLOOR-.45, FLOOR-.4), 'seat')
        for y in (2.1, 4.3):
            b.beam((5.5, s*y, FLOOR-.45), (8.6, s*y, FLOOR-.45), .08, 'galv')
    b.board('#1f1d1b|#e6c34a|→  VISTA DEL SOL     12 MIN', (5.52, -1.9, 12.0), (5.52, 1.9, 12.0), (5.52, -1.9, 12.6))
    return b


def tower():
    """A tower of the cable car, 25 m high, on a pad of 2 x 2 modules. Put one about every 150 m. The cables pass at 24.6 m."""
    b = Build(103)
    b.box((-3, 3), (-3, 3), (-.6, CURB), 'concrete')
    b.box((-1.5, 1.5), (-1.5, 1.5), (CURB, .75), 'boards')
    hs, rs = [.75, 8.4, 16.2, 23.4], [.78, .66, .54, .42]
    for (z, r), (w, q) in zip(zip(hs, rs), zip(hs[1:], rs[1:])):
        b.lathe([(r, z), (q, w)], 'galv', 24)
        b.lathe([(q, w-.1), (q+.16, w-.1), (q+.16, w+.1), (q-.02, w+.1)], 'galv', 24)
        for a in np.linspace(0, 2*pi, 13)[:-1]:
            b.rod(((q+.09)*cos(a), (q+.09)*sin(a), w-.16), ((q+.09)*cos(a), (q+.09)*sin(a), w+.16), .03, 'steel', 5)
    b.lathe([(.95, .75), (.95, .82), (.78, .82)], 'galv', 24)
    # Ladder with a cage.
    for y in (-.22, .22):
        b.beam((-1.02, y, 1), (-.72, y, 23.3), .05, 'galv')
    for z in np.arange(1.2, 23.3, .33):
        x = -1.02+.3*(z-1)/22.3
        b.beam((x, -.22, z), (x, .22, z), .028, 'galv')
    for z in np.arange(3.2, 23.3, 1.1):
        x = -1.02+.3*(z-1)/22.3
        b.pipe([(x-.62*sin(a), -.36*cos(a), z) for a in np.linspace(0, pi, 7)], .02, 'galv', 4)
    # Arms, roller trains and walkways.
    for x in (-.35, .35):
        b.beam((x, -4.4, 23.7), (x, 4.4, 23.7), .22, 'galv', .45)
    b.beam((0, -1.6, 23.6), (0, 0, 21.8), .2, 'galv')
    b.beam((0, 1.6, 23.6), (0, 0, 21.8), .2, 'galv')
    for s in (-1, 1):
        y = s*SIDE
        b.beam((-2.9, y+s*.34, 24.2), (2.9, y+s*.34, 24.2), .12, 'galv', .22)
        b.beam((0, y+s*.34, 23.8), (0, y+s*.34, 24.3), .3, 'galv')
        for x in np.linspace(-2.7, 2.7, 10):
            b.at(x, y, ROPE-.22, tip=pi/2).lathe([(.06, -.09), (.17, -.09), (.14, 0), (.17, .09), (.06, .09)], 'rubber', 12)
        b.at()
        b.box((-3.1, 3.1), sorted((y+s*.55, y+s*1.15)), (23.55, 23.6), 'seat')
        for x in np.linspace(-3.1, 3.1, 5):
            b.beam((x, y+s*1.15, 23.6), (x, y+s*1.15, 24.65), .045, 'galv')
        for h in (.55, 1.05):
            b.beam((-3.1, y+s*1.15, 23.6+h), (3.1, y+s*1.15, 23.6+h), .045, 'galv')
    for y in (-4.4, 4.4):
        b.beam((0, y, 23.8), (0, y*.86, 26.4), .14, 'galv')
    b.beam((0, -3.9, 26.4), (0, 3.9, 26.4), .16, 'galv')
    b.at(0, 0, 26.4).lathe([(.1, 0), (.1, .3), (.02, .34)], 'red', 10)
    b.at()
    b.board('#d8b13c|#26231f|T-07', (-.55, -.79, 2.6), (.55, -.79, 2.6), (-.55, -.79, 3.3))
    for i in range(7):  # posters that nobody takes off
        a, z = b.rng.uniform(-2.6, -.4), b.rng.uniform(1.1, 2.2)
        p = [np.array([.8*cos(a+d), .8*sin(a+d), z+h]) for d, h in ((-.25, 0), (.25, 0), (.25, .55), (-.25, .55))]
        b.quads(p, ('white', 'red', 'kiosk_yellow', 'teal')[i % 4])
    return b


def span():
    """150 m of the two cables between two towers, with a sag of 3 m. The ends are at 24.6 m, as on the tower. Stretch it for another distance."""
    b = Build(104)
    for s in (-1, 1):
        b.pipe([(x, s*SIDE, ROPE-3*(1-(x/75)**2)) for x in np.linspace(-75, 75, 25)], .035, 'rubber', 6, ends=False)
    b.pipe([(x, 0, 26.45-2.2*(1-(x/75)**2)) for x in np.linspace(-75, 75, 25)], .02, 'rubber', 4, ends=False)
    return b


def cabin():
    """A cabin for ten people, 2.6 m long, with its arm. The origin is on the cable, and the cabin hangs 5.4 m below it."""
    b = Build(105)
    low, high = -5.4, -3.05
    ring = lambda k, z: [(x*k, y*k, z) for x, y in ((-1.3, -.62), (-.95, -1.0), (.95, -1.0), (1.3, -.62), (1.3, .62), (.95, 1.0), (-.95, 1.0), (-1.3, .62))]
    levels = [(.82, low, 'cabin_yellow'), (1, low+.35, 'cabin_yellow'), (1.02, low+.95, 'glass'), (.97, high-.25, 'cabin_yellow'), (.8, high, 'cabin_yellow')]
    for (k, z, kind), (q, w, _) in zip(levels, levels[1:]):
        a, c = ring(k, z), ring(q, w)
        for i in range(8):
            j = (i+1) % 8
            b.quads([a[i], a[j], c[j], c[i]], kind)
            if kind == 'glass':
                b.beam(a[i], c[i], .07, 'cabin_yellow')
    b.add([(ring(.8, high)[0], ring(.8, high)[i], ring(.8, high)[i+1]) for i in range(1, 7)], 'cabin_yellow')
    b.add([(ring(.82, low)[0], ring(.82, low)[i+1], ring(.82, low)[i]) for i in range(1, 7)], 'rubber')
    for s in (-1, 1):  # doors on the sides, a bumper below
        for x in (-.45, 0, .45):
            b.beam((x, s*1.0, low+.36), (x, s*1.0, high-.28), .05, 'rubber')
        b.beam((-.95, s*1.06, low+.3), (.95, s*1.06, low+.3), .09, 'rubber')
    b.at(0, 0, high+.02, tip=.0).box((-.75, .75), (-.5, .5), (0, .05), 'solar')
    b.at().pipe([(0, 0, high), (0, 0, high+.5), (0, .62, high+1.1), (0, .62, -.5), (0, .3, -.12), (0, 0, 0)], .06, 'galv', 10)
    b.box((-.5, .5), (-.12, .2), (-.08, .16), 'galv')
    b.board('#d8b13c|#26231f|118', (-.85, -1.005, low+.45), (-.5, -1.005, low+.45), (-.85, -1.005, low+.7))
    return b


COARSE.update({'cable-tower': .9, 'cable-span': .3, 'cable-station-hall': 1.6, 'cable-station-end': 1.6})
PIECES = {'cable-station-hall': station_hall, 'cable-station-end': station_end, 'cable-tower': tower, 'cable-span': span, 'cable-cabin': cabin}
