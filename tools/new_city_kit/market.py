"""The new Mercado Central: a hall of curved trusses, a front of glass and steel, and what happens inside. The hall runs along x and the street is at -y."""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, Build, cells_tiles, painted, plain, solid
import tower  # noqa: F401  for its materials

DEEP, CLEAR = 9., 6.2   # half the depth of the hall, and the height of its eaves

solid.MATERIALS.update(
    tile_white=(cells_tiles(400, '#d5d2c8'), 1.5, .35, 0), green_steel=(painted(401, '#2f6b56', .95, .16), 3, .6, 0), stall_green=(painted(402, '#6c8479', .9, .2), 3, .85, 0), stall_red=(painted(403, '#9c5a48', .9, .2), 3, .85, 0),
    stall_sand=(painted(404, '#b09a78', .9, .2), 3, .85, 0), stall_blue=(painted(405, '#4f7d96', .9, .2), 3, .85, 0), clear=(plain(406, '#a9c4c4', .12), 2, .06, 0), floor_tile=(cells_tiles(407, '#9c9488'), 2.4, .6, 0),
    fruit_orange=(plain(408, '#d98a2b', .2), .3, .6, 0), fruit_green=(plain(409, '#7f9c3a', .3), .3, .6, 0), fruit_red=(plain(410, '#a8352c', .25), .3, .5, 0), fruit_yellow=(plain(411, '#dbb43c', .2), .3, .6, 0),
    crate=(painted(412, '#a98558', .93, .2, '#6e573c'), 1, .9, 0), bulb=(plain(413, '#fff0cf', 0), 1, .3, 0))
solid.CLEAR['clear'] = .28
solid.GLOW.update(bulb=(3.0, 2.3, 1.4))


def arch(u):
    """The lower line of the roof for u from -1 (street) to 1: height above the eaves."""
    return 3.4*(1-np.abs(u)**2.2)


def truss(b, x, kind='green_steel'):
    us = np.linspace(-1, 1, 13)
    low = [np.array([x, u*DEEP, CLEAR+arch(u)*.72]) for u in us]
    top = [np.array([x, u*(DEEP+.3), CLEAR+.55+arch(u)]) for u in us]
    b.pipe(low, .07, kind, 8)
    b.pipe(top, .08, kind, 8)
    for i in range(12):
        b.beam(low[i], top[i+1] if i % 2 else top[i], .06, kind)
        b.beam(low[i+1] if i % 2 == 0 else low[i], top[i] if i % 2 == 0 else top[i+1], .06, kind)


def hall():
    """A bay of the hall, 6 m along x and 18 m deep, 6.2 m clear at the sides and 9 m in the middle: columns, trusses, ribbed roof with clear strips, tiled floor."""
    b = Build(410)
    b.box((-3, 3), (-DEEP, DEEP), (-.2, CURB), 'floor_tile')
    truss(b, -3)
    truss(b, 0)
    for s in (-1, 1):
        b.box((-3.2, -2.8), sorted((s*(DEEP-.45), s*DEEP)), (CURB, CLEAR+.2), 'boards')
        b.box((-3.24, -2.76), sorted((s*(DEEP-.5), s*(DEEP+.02))), (CURB, 1.5), 'tile_white')
        b.beam((-3, s*(DEEP-.2), CLEAR+.3), (3, s*(DEEP-.2), CLEAR+.3), .2, 'green_steel', .35)
    us = np.linspace(-1.06, 1.06, 15)
    for i in range(14):
        kind = 'clear' if i in (4, 9) else 'zinc'
        a, c = ((u*(DEEP+.3), CLEAR+.68+float(arch(min(1, abs(u))))-(abs(u) > 1)*.25) for u in (us[i], us[i+1]))
        q = [(-3, *a), (3, *a), (3, *c), (-3, *c)]
        b.quads(q, kind)
        b.quads([tuple(np.array(p)-(0, 0, .05)) for p in q[::-1]], kind, shade=.7)
    for y in (-5.5, 0, 5.5):
        z = CLEAR+arch(y/DEEP)*.72-.9
        for x in (-1.5, 1.5):
            b.rod((x, y, z+.1), (x, y, z+.95), .012, 'rubber', 4)
            b.at(x, y, z).lathe([(.28, .02), (.1, .18), (.05, .2)], 'green_steel', 14)
            b.lathe([(.01, .03), (.1, .03)][::-1], 'bulb', 12)
            b.at()
    b.pipe([(-3, -DEEP+1.1, CLEAR-.1), (3, -DEEP+1.1, CLEAR-.1)], .05, 'galv', 6, ends=False)
    return b


def front():
    """6 m of the street front, 9.5 m high: a wall of glass in green steel that leans out, a roof over the sidewalk, and wide doors that stay open."""
    b = Build(411)
    G = 'green_steel'
    lean = lambda z: -.5-(z-3.4)*.16
    for x in (-3, -1.5, 0, 1.5):
        b.beam((x, lean(3.4), 3.4), (x, lean(9.4), 9.4), .12, G, .2)
    for z in (3.4, 4.9, 6.4, 7.9, 9.4):
        b.beam((-3, lean(z), z), (3, lean(z), z), .1 if z not in (3.4, 9.4) else .22, G)
    for i in range(4):
        x0, x1 = -3+i*1.5+.05, -1.5+i*1.5-.05
        for j, z in enumerate((3.45, 4.95, 6.45, 7.95)):
            if (i, j) == (2, 3):  # one pane that was never replaced
                b.quads([(x0, lean(z)-.02, z), (x1, lean(z)-.02, z), (x1, lean(z+1.4)-.02, z+1.4), (x0, lean(z+1.4)-.02, z+1.4)], 'plywood')
                continue
            b.quads([(x0, lean(z), z), (x1, lean(z), z), (x1, lean(z+1.4), z+1.4), (x0, lean(z+1.4), z+1.4)], 'clear')
            b.quads([(x1, lean(z)+.02, z), (x0, lean(z)+.02, z), (x0, lean(z+1.4)+.02, z+1.4), (x1, lean(z+1.4)+.02, z+1.4)], 'clear', shade=.8)
    b.quads([(-3, lean(9.5), 9.5), (3, lean(9.5), 9.5), (3, .6, 9.9), (-3, .6, 9.9)], 'zinc')
    for x in (-3, 2.75):
        b.box((x, x+.25), (-.3, .2), (-.1, 3.4), 'boards')
    b.box((-3, 3), (-.3, .2), (3.1, 3.5), 'boards')
    for x0, x1 in ((-2.7, -1.5), (1.5, 2.7)):  # folding doors pushed aside
        for k in range(3):
            a = x0+.06+k*.14 if x0 < 0 else x1-.06-k*.14
            b.at(a, -.45, CURB, turn=.12*(-1)**k).box((-.025, .025), (-.5, .5), (0, 2.9), G)
            b.box((-.03, .03), (-.4, .4), (1.1, 2.7), 'clear')
    b.at()
    b.quads([(-3, -3.4, 3.15), (3, -3.4, 3.15), (3, -.5, 3.6), (-3, -.5, 3.6)], 'clear')
    b.quads([(-3, -.5, 3.55), (3, -.5, 3.55), (3, -3.4, 3.1), (-3, -3.4, 3.1)], 'clear', shade=.8)
    for x in (-3, -1, 1, 3):
        b.beam((x, -.4, 3.5), (x, -3.45, 3.05), .09, G, .16)
    b.beam((-3, -3.45, 3.1), (3, -3.45, 3.1), .1, G, .22)
    return b


def sign_bay():
    """The same front with the name of the market over its doors, for the middle."""
    b = front()
    b.box((-2.9, 2.9), (-.95, -.75), (3.75, 4.75), 'green_steel')
    b.board('#2f6b56|#efe6c8|MERCADO CENTRAL', (-2.8, -.96, 3.85), (2.8, -.96, 3.85), (-2.8, -.96, 4.65))
    return b


def gable():
    """The open end of the hall, 18 m wide: steel, a grille of louvres that lets the smoke out, and rolling gates. It stands at the -x end of a bay and looks to -x."""
    b = Build(412)
    truss(b, 0)
    for y in (-9, -4.5, 0, 4.5, 9):
        h = CLEAR+arch(y/DEEP)*.72
        b.beam((0, y, CURB), (0, y, h), .22, 'green_steel')
    for k, z in enumerate(np.arange(4.2, 9.4, .3)):
        wide = DEEP if z < CLEAR else DEEP*max(0, 1-(z-CLEAR)/(3.4*.72))**(1/2.2)
        if wide > .5:
            b.at(-.1, 0, z, roll=-.7).box((-.13, .13), (-wide, wide), (-.012, .012), 'galv')
    b.at()
    b.beam((0, -9, 4.1), (0, 9, 4.1), .25, 'green_steel', .4)
    for y0 in (-9, 4.5):
        b.box((-.06, .0), (y0+.15, y0+4.35), (CURB, 3.9), 'zinc')
    for y0 in (-4.5, 0):
        b.box((-.2, .1), (y0+.15, y0+4.35), (3.5, 3.95), 'zinc')
    b.board('#2f6b56|#efe6c8|PUERTA 3   PESCADO Y COMIDAS', (-.14, 4.2, 3.98), (-.14, -4.2, 3.98), (-.14, 4.2, 4.25))
    return b


def heap(b, x, y, z, wide, kind, rng, rows=3):
    """Fruit built up in steps."""
    r = .055
    for k in range(rows):
        n = int((wide-.1)/(2*r))-k
        for i in range(0, n, 1+b.level):
            b.at(x-(n-1)*r+i*2*r, y+k*.085, z+r+k*.088, turn=rng.uniform(0, 6)).lathe([(.005, -r), (r*.75, -r*.66), (r, 0), (r*.75, r*.66), (.005, r)], kind, 7, shade=rng.uniform(.85, 1.1))
    b.at()


def stall():
    """A fruit stall of the hall, 3 x 3 m: low painted walls that step down to the front, steps full of fruit, a price on each heap, a scale and a bulb."""
    b = Build(413)
    rng = b.rng
    for s in (-1, 1):
        for y0, y1, h in ((.3, 1.5, 1.9), (-.6, .3, 1.35), (-1.3, -.6, .85)):
            b.box(sorted((s*1.38, s*1.5)), (y0, y1), (0, h), 'stall_green')
    b.box((-1.5, 1.5), (1.38, 1.5), (0, 2.3), 'stall_green')
    b.box((-1.38, 1.38), (-1.3, -1.2), (0, .55), 'stall_green')
    fruits = ('fruit_orange', 'fruit_green', 'fruit_red', 'fruit_yellow')
    for k, (y, z) in enumerate(((-1.1, .55), (-.72, .78), (-.34, 1.01))):
        b.box((-1.36, 1.36), (y-.16, y+.2), (z-.06, z), 'crate')
        b.box((-1.36, 1.36), (y-.18, y-.15), (z-.06, z+.07), 'crate')
        for i in range(4):
            x = -1.02+i*.68
            heap(b, x, y-.08, z, .6, fruits[(i+k*3) % 4], rng)
            b.at(x+.1, y+.16, z+.26, tip=-.15).box((-.1, .1), (-.004, .004), (0, .13), 'clean')
            b.at().beam((x+.1, y+.17, z), (x+.1, y+.17, z+.28), .012, 'crate')
    for z in (1.5, 1.9):
        b.box((-1.3, 1.3), (1.1, 1.38), (z, z+.03), 'galv')
        for i in range(9):
            b.box((-1.2+i*.28, -1.02+i*.28), (1.14, 1.34), (z+.03, z+.03+rng.uniform(.12, .26)), ('fruit_red', 'clean', 'stall_blue', 'fruit_yellow')[rng.integers(4)])
    b.box((.75, 1.15), (.35, .7), (0, .95), 'crate')
    b.box((.8, 1.1), (.4, .65), (.95, 1.03), 'galv')
    b.at(.95, .52, 1.03).lathe([(.02, 0), (.02, .1), (.16, .12), (.17, .15), (.01, .13)], 'galv', 14)
    b.at().pipe([(-1.45, 1.4, 2.28), (-1.45, -.6, 2.5), (1.45, -.6, 2.5), (1.45, 1.4, 2.28)], .015, 'galv', 5)
    b.rod((.2, -.6, 2.5), (.2, -.6, 2.1), .008, 'rubber', 4)
    b.at(.2, -.6, 2.02).lathe([(.01, 0), (.05, .04), (.03, .1), (.02, .1)], 'bulb', 10)
    b.at()
    b.board('#6c8479|#efe6c8|PUESTO 84  SEÑORA NÉLIDA', (-1.3, 1.37, 2.06), (1.3, 1.37, 2.06), (-1.3, 1.37, 2.28))
    for x, y in ((-1.1, -1.7), (-.5, -1.75)):
        b.box((x-.24, x+.24), (y-.17, y+.17), (0, .28), 'crate')
        heap(b, x, y-.08, .24, .42, 'fruit_green', rng, 2)
    return b


def kitchen():
    """A cooking stall, 3 x 2.4 m: a counter with white tiles, four stools, pots on the fire, a menu written by hand, and a hood with its pipe."""
    b = Build(414)
    b.box((-1.5, 1.5), (-.75, -.35), (0, 1.0), 'tile_white')
    b.box((-1.55, 1.55), (-.95, -.3), (1.0, 1.05), 'galv')
    b.box((-1.5, 1.5), (1.05, 1.2), (0, 2.6), 'tile_white')
    for s in (-1, 1):
        b.box(sorted((s*1.4, s*1.5)), (-.35, 1.05), (0, 1.3), 'stall_red')
    b.box((-1.35, 1.35), (.45, 1.05), (0, .9), 'tile_white')
    b.box((-1.35, 1.35), (.42, 1.05), (.9, .94), 'galv')
    for x, r, h in ((-1.0, .2, .3), (-.45, .24, .36), (.1, .17, .2)):
        b.at(x, .75, .97).lathe([(r, 0), (r, h), (r+.02, h), (r+.02, h+.02), (.03, h+.07), (.03, h+.11), (.01, h+.11)], 'chrome', 20)
    b.at(.75, .75, .94).lathe([(.05, 0), (.27, .1), (.28, .12), (.05, .04)], 'rubber', 18)
    b.at()
    hood = [(-1.3, .3), (.5, .3), (.5, 1.05), (-1.3, 1.05)]
    for (x0, y0), (x1, y1) in zip(hood, hood[1:]+hood[:1]):
        c = lambda x, y: (-.4+(x+.4)*.35, .75+(y-.75)*.5, 2.5)
        b.quads([(x0, y0, 1.9), (x1, y1, 1.9), c(x1, y1), c(x0, y0)], 'galv')
    b.pipe([(-.4, .75, 2.45), (-.4, .75, 4.4)], .14, 'galv', 14)
    for i in range(4):
        x = -1.1+i*.74
        b.at(x, -1.3, 0).lathe([(.17, 0), (.15, .02), (.03, .04), (.03, .68), (.17, .69), (.17, .74), (.01, .75)], 'stall_red', 16)
    b.at()
    for i, (x, kind) in enumerate(((-1.1, 'clean'), (-.35, 'clean'), (.9, 'stall_blue'))):
        b.at(x, -.68, 1.05).lathe([(.05, 0), (.13, .02), (.14, .05), (.1, .04), (.01, .035)], kind, 16)
        b.lathe([(.01, .045), (.09, .045)][::-1], ('fruit_orange', 'fruit_green', 'fruit_yellow')[i], 12)
    b.at()
    for x in (-.02, .1):
        b.at(x, -.5, 1.05).lathe([(.035, 0), (.035, .14), (.012, .18), (.012, .22), (.01, .22)], 'fruit_red' if x > 0 else 'fruit_yellow', 10)
    b.at()
    b.board('#23302a|#efe6c8|HOY|CALDO DE GALLINA  12|LOCRO  10   CEVICHE  16', (.1, 1.045, 1.7), (1.4, 1.045, 1.7), (.1, 1.045, 2.5))
    b.board('#9c5a48|#f3e7c4|COCINA DE ROSA', (-1.5, -.76, .62), (1.5, -.76, .62), (-1.5, -.76, .92))
    return b


PIECES = {'market-hall': hall, 'market-front': front, 'market-front-sign': sign_bay, 'market-gable': gable, 'fruit-stall': stall, 'market-kitchen': kitchen}
COARSE.update({'market-hall': 1.3, 'market-front': 1.1, 'market-front-sign': 1.1, 'market-gable': 1.2, 'fruit-stall': .7, 'market-kitchen': .7})
