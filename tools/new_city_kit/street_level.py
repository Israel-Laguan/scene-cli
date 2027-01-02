"""Street pieces of the new city: cycle track, shared bikes, shelter, kiosk, bollards, charger, shade canopy and play corner."""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, Build, bench, wavy


def cycle_track():
    """6 m of a cycle track for both ways, 3 m wide, level with the sidewalk: smooth asphalt between brick strips, a yellow centre line, and kerb blocks."""
    b = Build(121)
    b.box((-3, 3), (-1.5, 1.5), (-.25, CURB-.004), 'concrete')
    b.box((-3, 3), (-1.2, 1.14), (CURB-.004, CURB), 'track')
    for y0, y1 in ((-1.5, -1.2), (1.14, 1.3)):
        b.box((-3, 3), (y0, y1), (CURB-.004, CURB+.002), 'brick_pave')
    for y in (-1.1, 1.04):
        b.box((-3, 3), (y-.04, y+.04), (CURB, CURB+.006), 'white_line')
    for x in (-2.6, -.6, 1.4):
        b.box((x, x+1.2), (-.08, .02), (CURB, CURB+.006), 'yellow_line')
    for i in range(6):
        b.extrude([(1.3, CURB-.01), (1.5, CURB-.01), (1.48, CURB+.14), (1.32, CURB+.14)], -3+i+.02, -3+i+.98, 'yellow_line' if i % 2 else 'rubber')
    for s, x in ((1, -1.2), (-1, 1.3)):  # an arrow in each lane
        y, z = -.58*s-.02, CURB+.007
        b.quads([(x-.5*s, y-.05, z), (x+.15*s, y-.05, z), (x+.15*s, y+.05, z), (x-.5*s, y+.05, z)][::s], 'white_line')
        t = [(x+.15*s, y-.2, z), (x+.6*s, y, z), (x+.15*s, y+.2, z)]
        b.add([t if s > 0 else t[::-1]], 'white_line')
    return b


def bike(b, x, lean=0.):
    """A shared bike that looks to -y, with a basket and mudguards."""
    b.at(x, 0, 0, roll=lean)
    for y in (-.53, .53):
        b.at(x, y, .34, roll=pi/2+lean)
        b.lathe([(.3, -.025), (.335, -.02), (.335, .02), (.3, .025)], 'rubber', 22)
        b.lathe([(.285, .02), (.285, -.02), (.3, -.02), (.3, .02)][::-1], 'galv', 22)
        for a in np.linspace(0, pi, 6)[:-1]:
            b.beam((.29*cos(a), .29*sin(a), 0), (-.29*cos(a), -.29*sin(a), 0), .012, 'galv')
    b.at(x, 0, 0, roll=lean)
    T = 'teal'
    for p, q, r in (((0, -.42, .88), (0, -.05, .32), .035), ((0, -.05, .32), (0, .2, .82), .028), ((0, -.05, .32), (0, .53, .34), .022), ((0, .53, .34), (0, .17, .72), .018),
                    ((0, -.53, .34), (0, -.42, .95), .025)):
        b.rod(p, q, r, T, 8)
    b.pipe([(-.27, -.3, 1.08), (-.2, -.4, 1.05), (0, -.42, 1.0), (.2, -.4, 1.05), (.27, -.3, 1.08)], .017, 'rubber', 6)
    b.rod((0, .2, .8), (0, .23, .95), .018, 'galv', 6)
    b.extrude([(-.07, .06), (.07, .06), (.1, .36), (-.1, .36)], .95, 1.01, 'rubber', axis='z')
    b.box((-.16, .16), (-.78, -.48), (.78, .8), 'galv')
    for s in (-1, 1):
        b.box(sorted((s*.15, s*.16)), (-.78, -.48), (.8, 1.0), 'white')
        b.box((-.16, .16), sorted((-.63+s*.14, -.63+s*.15)), (.8, 1.0), 'white')
    b.pipe([(0, .53+.37*cos(a), .34+.37*sin(a)) for a in np.linspace(-.1, 2.2, 8)], .03, T, 5)
    b.box((-.09, .09), (-.12, .0), (.27, .37), 'rubber')
    b.at()


def bike_rack():
    """A rack of shared bikes, 6 m long, with six bikes, two empty docks, a card post and a small solar panel."""
    b = Build(122)
    b.box((-3, 3), (-.98, -.8), (0, .07), 'galv')
    b.box((-3, 3), (.72, .8), (0, .05), 'galv')
    for i in range(8):
        x = -2.3+i*.62
        b.box((x-.05, x+.05), (-1.0, -.78), (.07, .74), 'teal')
        b.box((x-.045, x+.045), (-1.01, -1.0), (.55, .7), 'green_lamp' if i in (2, 6) else 'red')
        if i not in (2, 6):
            bike(b, x+.0, b.rng.normal(0, .03))
    b.box((-2.95, -2.65), (-.55, -.2), (0, 2.2), 'teal')
    b.box((-2.92, -2.68), (-.56, -.55), (1.2, 1.55), 'screen')
    b.board('#2b837c|#efe9da|BICI|LAS|FLORES', (-2.93, -.565, 1.62), (-2.67, -.565, 1.62), (-2.93, -.565, 2.12))
    b.at(-2.8, -.38, 2.5, tip=.5).box((-.45, .45), (-.3, .3), (0, .03), 'solar')
    b.at().rod((-2.8, -.38, 2.2), (-2.8, -.38, 2.5), .03, 'galv', 8)
    return b


def shelter():
    """A bus shelter of 4 x 1.5 m with a bench, a light box that has yellowed, a bent roof and a stop flag. People wait on the side of -y."""
    b = Build(123)
    for x in (-1.9, 0, 1.9):
        b.at().rod((x, .62, -.1), (x, .62, 2.55), .05, 'galv', 12)
        b.pipe([(x, .62, 2.5), (x, .3, 2.66), (x, -.85, 2.56)], .04, 'galv', 8)
        b.at(x, .62, 0).lathe([(.13, 0), (.13, .02), (.05, .02)], 'steel', 12)
    b.at()
    roof = [(.82, 2.5), (.35, 2.72), (-.3, 2.74), (-.95, 2.6)]
    for (y, z), (w, v) in zip(roof, roof[1:]):
        b.quads([(-2.1, w, v), (2.1, w, v), (2.1, y, z), (-2.1, y, z)], 'teal')
        b.quads([(-2.1, y, z-.03), (2.1, y, z-.03), (2.1, w, v-.03), (-2.1, w, v-.03)], 'ceiling')
    for x0, x1 in ((-1.85, -.05), (.05, 1.85)):
        b.box((x0, x1), (.6, .615), (.35, 2.2), 'glass')
    b.box((-1.7, .9), (.05, .42), (.43, .47), 'seat')
    for x in (-1.3, .5):
        b.beam((x, .25, .43), (x, .6, .3), .05, 'galv')
    b.box((1.78, 1.98), (-.75, .5), (.25, 2.3), 'galv')
    b.board('#d9c98f|#8c2a3a|EL RÍO|VUELVE|FESTIVAL|15 AGOSTO', (1.775, .42, .4), (1.775, -.67, .4), (1.775, .42, 2.15))
    b.board('#cfc08a|#1f4f52|¿LUZ|CARA?|SOL|PROPIO', (1.985, -.67, .4), (1.985, .42, .4), (1.985, -.67, 2.15))
    b.rod((-2.5, -.6, -.1), (-2.5, -.6, 3.0), .035, 'galv', 10)
    b.box((-2.5, -1.95), (-.62, -.58), (2.35, 2.95), 'blue_sign')
    b.board('#2b5f9a|#efe9da|PARADERO|T3  A1|N07', (-2.48, -.625, 2.37), (-1.97, -.625, 2.37), (-2.48, -.625, 2.93))
    return b


def kiosk():
    """A news and snack kiosk of sheet steel, 2.2 x 1.7 m, yellow, with its hatch open, papers on a string, crates and a radio."""
    b = Build(124)
    b.box((-1.25, 1.25), (-1.0, 1.0), (-.1, .12), 'concrete')
    K = 'kiosk_yellow'
    b.box((-1.1, 1.1), (.78, .85), (.12, 2.3), K)
    for s in (-1, 1):
        b.box(sorted((s*1.03, s*1.1)), (-.85, .85), (.12, 2.3), K)
        b.beam((s*1.07, -.82, .12), (s*1.07, -.82, 2.3), .07, 'steel')
    b.box((-1.1, 1.1), (-.85, -.78), (.12, 1.0), K)
    b.box((-1.1, 1.1), (-1.1, -.55), (1.0, 1.05), 'galv')
    b.box((-1.2, 1.2), (-.95, .95), (2.3, 2.4), K)
    b.box((-1.03, 1.03), (-.78, .78), (.12, .14), 'dark')
    b.quads([(-1.08, -.86, 2.28), (-1.08, -1.95, 2.52), (1.08, -1.95, 2.52), (1.08, -.86, 2.28)][::-1], K)
    b.quads([(-1.08, -.86, 2.26), (-1.08, -1.95, 2.5), (1.08, -1.95, 2.5), (1.08, -.86, 2.26)], K, shade=.8)
    for s in (-1, 1):
        b.beam((s*1.0, -.84, 1.75), (s*1.0, -1.85, 2.47), .03, 'steel')
    for z in (1.35, 1.72):
        b.box((-.95, .95), (.45, .76), (z, z+.03), 'galv')
    colours = ('red', 'white', 'teal', 'lamp', 'bus_red', 'blue_sign')
    for i in range(44):  # packets on the shelves and the counter
        x = -.9+(i % 15)*.125
        y, z = (.6, (1.38, 1.75)[i//15]) if i < 30 else (-.72, 1.05)
        h = b.rng.uniform(.1, .2)
        b.box((x, x+.09), (y-.05, y+.05), (z, z+h), colours[b.rng.integers(6)])
    b.pipe([(-1.0, -1.3, 2.05), (0, -1.3, 1.99), (1.0, -1.3, 2.05)], .008, 'rubber', 4)
    for i, x in enumerate(np.linspace(-.85, .85, 6)):
        b.box((x-.13, x+.13), (-1.31, -1.3), (1.62, 2.0), 'white', shade=b.rng.uniform(.85, 1.1))
        b.box((x-.11, x+.11), (-1.316, -1.31), (1.86, 1.96), ('red', 'rubber', 'blue_sign')[i % 3])
    b.board('#b9801a|#7a1f1c|DOÑA LUCHA|GOLOSINAS Y RECARGAS', (-1.0, -.86, .3), (1.0, -.86, .3), (-1.0, -.86, .9))
    b.board('#c88f1c|#efe3c0|FLORCOLA|BIEN HELADA', (1.105, -.7, .7), (1.105, .7, .7), (1.105, -.7, 1.7))
    b.box((1.25, 1.6), (-.7, -.2), (0, .32), 'teal')
    b.box((1.25, 1.6), (-.68, -.22), (.32, .64), 'red')
    b.box((-.2, .2), (-.3, 0), (2.4, 2.46), 'solar')
    return b


def bollards():
    """3 m of sidewalk edge: three concrete bollards, one of them tilted by a car, a bin and a bench."""
    b = Build(125)
    for x, lean in ((-1.3, 0), (0, .16), (1.3, 0)):
        b.at(x, -.7, 0, roll=lean).lathe([(.14, -.1), (.14, .95), (.11, 1.04), (.01, 1.07)], 'concrete', 16)
        b.lathe([(.143, .74), (.143, .88)], 'yellow_line', 16)
    bench(b, -.45, .55, 0, 1.9)
    b.at(1.1, .5, 0).lathe([(.05, 0), (.05, .3)], 'galv', 8)
    b.lathe([(.01, .28), (.2, .28), (.24, .95), (.26, .97), (.22, .97), (.19, .4)], 'teal', 18)
    b.lathe([(.05, 1.25), (.27, 1.2), (.27, 1.24), (.01, 1.33)], 'teal', 18)
    for a in (0, 2.1, 4.2):
        b.beam((.22*cos(a), .22*sin(a), .95), (.22*cos(a), .22*sin(a), 1.22), .02, 'galv')
    b.at()
    return b


def charger():
    """A charging point for two cars on a concrete foot, with cables that nobody hangs up, a sign and two posts that protect it."""
    b = Build(126)
    b.box((-.9, .9), (-.45, .45), (-.1, .14), 'concrete')
    b.box((-.4, .4), (-.24, .24), (.14, 2.0), 'clean')
    b.box((-.43, .43), (-.27, .27), (2.0, 2.07), 'teal')
    b.box((-.28, .28), (-.255, -.24), (1.25, 1.65), 'screen')
    b.box((-.4, .4), (-.247, -.24), (.9, .98), 'green_lamp')
    b.board('#c9c4b6|#1f6f68|CARGA|SOLAR', (-.36, -.25, 1.7), (.36, -.25, 1.7), (-.36, -.25, 1.96))
    for s in (-1, 1):
        b.at().box(sorted((s*.4, s*.48)), (-.12, .12), (1.0, 1.3), 'rubber')
        b.pipe([(s*.46, 0, 1.05), (s*.75, -.2, .5), (s*.95, -.6, .06), (s*.6, -.95, .04), (s*.95, -1.2, .04), (s*1.25, -.9, .05), (s*1.1, -.6, .05)], .022, 'rubber', 6)
        b.at(s*.75, -.38, .14).lathe([(.06, 0), (.06, .8), (.01, .84)], 'yellow_line', 12)
    b.at().rod((.72, .3, .1), (.72, .3, 2.9), .03, 'galv', 8)
    b.board('#2b5f9a|#efe9da|SOLO|CARGA', (.48, .26, 2.3), (.96, .26, 2.3), (.48, .26, 2.85))
    b.box((.48, .96), (.262, .28), (2.3, 2.85), 'galv')
    return b


def canopy():
    """One steel tree of a shade canopy: six leaning legs, a funnel of tubes, and a hexagon roof with timber slats, 15.2 m high. Several join edge to edge, 25 m apart."""
    b = Build(127)
    side, high = 14.5, 15.2
    hexa = lambda r, z, turn=0.: [np.array([r*cos(a+turn), r*sin(a+turn), z]) for a in np.arange(6)*pi/3]
    foot, ring, top = hexa(1.5, .25), hexa(2.3, 8.2, pi/6), hexa(side, high-.5)
    low_ring = hexa(1.75, 4.2, pi/12)
    for i in range(6):
        j = (i+1) % 6
        b.pipe([foot[i], low_ring[i], ring[i]], [.16, .15, .14], 'galv', 12)
        b.pipe([foot[j], ring[i]], .1, 'galv', 10)
        b.pipe([ring[i], ring[j]], .13, 'galv', 10)
        b.pipe([low_ring[i], low_ring[j]], .08, 'galv', 8)
        b.at(*foot[i][:2], 0).lathe([(.55, -.3), (.5, .18), (.01, .25)], 'boards', 14)
        b.at()
        c, d = top[i], top[j]
        for t in (0, .33, .67):  # the funnel
            b.pipe([ring[i], (ring[i]+c+(d-c)*t)/2-(0, 0, .9), c+(d-c)*t], [.11, .08, .06], 'galv', 8)
        b.pipe([c, d], .12, 'galv', 10)
        inner, outer = hexa(3.2, high-1.9), hexa(side, high)
        mid = hexa(8.6, high-.75)
        for p, q, n in ((inner, mid, 3), (mid, outer, 3)):  # slats below, sheet above, with a hole in the middle for rain
            a, e, f, g = p[i], p[j], q[j], q[i]
            b.quads([e-(0, 0, .12), a-(0, 0, .12), g-(0, 0, .12), f-(0, 0, .12)], 'timber')
            b.quads([a, e, f, g][::-1], 'zinc', shade=.95)
        b.quads([outer[i]-(0, 0, .45), outer[j]-(0, 0, .45), outer[j]+(0, 0, .08), outer[i]+(0, 0, .08)], 'timber', shade=.85)
        b.pipe([mid[i]-(0, 0, .25), mid[j]-(0, 0, .25)], .09, 'galv', 8)
        b.pipe([inner[i]-(0, 0, .25), inner[j]-(0, 0, .25)], .09, 'galv', 8)
        e = (ring[i]+ring[j])/2
        b.at(e[0], e[1], e[2]-.3).lathe([(.01, 0), (.16, 0), (.16, .22)], 'line_light', 10)
        b.at()
    b.lathe([(.45, -.2), (.45, .5), (.4, .55), (.01, .55)], 'boards', 16)
    b.pipe([(0, 0, .5), (0, 0, high-2.4)], .09, 'galv', 10)
    b.lathe([(.1, high-2.5), (1.2, high-2.0), (3.2, high-1.95)], 'zinc', 18)
    return b


def play():
    """A play corner of 9 x 9 m: a climbing tower with a yellow slide, swings, loose red pads with a hole in them, and a low wall to sit on."""
    b, n = Build(128), wavy(130)
    b.box((-4.5, 4.5), (-4.5, 4.5), (-.25, .0), 'concrete')
    for i in range(8):
        for j in range(8):
            if (i, j) in ((2, 3), (6, 1)):
                continue
            x, y = -4+i, -4+j
            lift = .05+b.rng.uniform(0, .012)+(.05 if (i, j) == (3, 3) else 0)
            b.box((x+.01, x+.99), (y+.01, y+.99), (0, lift), 'pad', shade=b.rng.uniform(.8, 1.15))
    b.box((-4.5, 4.5), (4.1, 4.5), (0, .45), 'boards')
    b.box((-4.5, -4.1), (-1.5, 4.5), (0, .45), 'boards')
    for x in (-2.6, -1.2):
        for y in (.6, 2.0):
            b.rod((x, y, 0), (x, y, 3.3), .06, 'teal', 10)
    b.box((-2.65, -1.15), (.55, 2.05), (1.5, 1.58), 'seat')
    b.extrude([(-.1, 3.0), (.7, 3.75), (1.5, 3.0)], -2.9, -.9, 'bus_red')
    b.at()
    for z in (2.0, 2.4):
        b.beam((-2.6, 2.0, z), (-1.2, 2.0, z), .05, 'teal')
        b.beam((-2.6, .6, z), (-2.6, 2.0, z), .05, 'teal')
    for z in np.arange(.3, 1.5, .3):
        b.beam((-2.6, .6, z), (-2.6, 2.0, z), .045, 'kiosk_yellow')
    slide = [(-1.9, .6, 1.58), (-1.9, .2, 1.5), (-1.9, -1.5, .55), (-1.9, -2.1, .32), (-1.9, -2.6, .3)]
    rows = [[(x+u, y, z+h) for u, h in ((-.3, .22), (-.27, .02), (.27, .02), (.3, .22))] for x, y, z in slide]
    b.sheet(rows[::-1], 'cabin_yellow', smooth=False)
    b.sheet(rows, 'cabin_yellow', smooth=False, shade=.8)
    b.beam((-1.9, -2.3, 0), (-1.9, -2.3, .3), .07, 'teal')
    for x in (.8, 3.8):
        for s in (-1, 1):
            b.rod((x, 1.2+s*1.0, 0), (x, 1.2, 2.5), .05, 'kiosk_yellow', 10)
    b.rod((.8, 1.2, 2.5), (3.8, 1.2, 2.5), .055, 'kiosk_yellow', 10)
    for x, swing in ((1.6, .0), (2.9, .35)):
        for s in (-.22, .22):
            b.beam((x+s, 1.2, 2.5), (x+s, 1.2+1.95*sin(swing), 2.5-1.95*cos(swing)), .018, 'steel')
        b.at(x, 1.2+1.95*sin(swing), 2.5-1.95*cos(swing), tip=swing).box((-.26, .26), (-.1, .1), (-.02, .02), 'rubber')
        b.at()
    b.at(2.4, -2.2, .05).lathe([(.05, 0), (.05, .5)], 'steel', 8)
    b.lathe([(.01, .5), (1.05, .5), (1.05, .56), (.01, .56)], 'teal', 24)
    for a in np.linspace(0, 2*pi, 5)[:-1]:
        b.pipe([(.95*cos(a), .95*sin(a), .55), (.95*cos(a), .95*sin(a), 1.1), (0, 0, 1.15)], .025, 'kiosk_yellow', 6)
    b.at()
    return b


COARSE.update({'bike-rack': .7, 'kiosk': .7, 'shade-canopy': 1.6, 'play-corner': .8, 'street-bollards': .6, 'car-charger': .45, 'bus-shelter': .55})
PIECES = {'cycle-track': cycle_track, 'bike-rack': bike_rack, 'bus-shelter': shelter, 'kiosk': kiosk, 'street-bollards': bollards, 'car-charger': charger,
          'shade-canopy': canopy, 'play-corner': play}
