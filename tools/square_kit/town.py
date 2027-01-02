"""The plan of the main square of Vieja Las Flores and of the blocks round it. Plain numbers, so that pictures and the USD stage use the same town.

Every function takes `put(name, x, y, z, turn, tip, size)`. x is east, y is north, z is up, in metres from the middle of the square. A turn of 0 looks south.
The name is a piece of this kit, or `old:`, `extra:`, `plant:` and `city:` with a piece of another one.
"""
from math import cos, pi, sin

import numpy as np

SOUTH, EAST, NORTH, WEST = 0., pi/2, pi, -pi/2  # which way a front looks
WIDTH = {'mud-house': 6, 'brick-block': 6, 'arcade-timber': 6, 'arcade-stone': 6, 'broken-house': 6, 'balcony-house': 9, 'three-shops-house': 9, 'old-theatre': 13, 'town-hall': 21, 'town-hall-new': 15}
COMMON = ('mud-house', 'mud-house', 'mud-house', 'brick-block', 'arcade-timber', 'arcade-timber', 'balcony-house', 'balcony-house', 'three-shops-house', 'broken-house', 'arcade-stone')
W, N, S_, E = -40.5, 30., -30., 40.5  # the fronts that look at the square


def front(put, x, y, turn, names, high=.15):
    """Houses side by side from a point, to the right of somebody who stands before them."""
    u = 0
    for name in names:
        wide = WIDTH[name]
        put(name, x+cos(turn)*(u+wide/2), y+sin(turn)*(u+wide/2), high, turn)
        u += wide
    return u


def some(rng, long, last=None):
    """Houses for a front of some length, in steps of 3 m, never the same twice in a row."""
    out = []
    while long >= 6:
        name = COMMON[rng.integers(len(COMMON))]
        if name == last or WIDTH[name] > long or long-WIDTH[name] == 3:
            if long in (6, 9) and WIDTH[name] == long:
                pass
            else:
                continue
        out.append(name)
        last, long = name, long-WIDTH[name]
    return out


def square(put, fiesta=False):
    """The block that stays open, 63 x 42 m, and everything that stands on it."""
    rng = np.random.default_rng(12)
    for x in np.arange(-30, 31, 3.):
        for y in np.arange(-19.5, 20, 3.):
            put('square-path', x, y, 0, pi/2 if abs(y) < 4 else 0)
    put('square-centre', 0, 0, .012)
    put('bandstand', 0, 0, .15)
    put('lobed-fountain', -18, 0, .15)
    put('bust', 17, 0, .15, EAST)
    put('flagpoles', 27.5, 0, .15, EAST)
    put('town-letters', -14, -19, .15)
    for i, (x, y) in enumerate((x, y) for x in (-25, -17.5, -10, 10, 17.5, 25) for y in (-10.5, 10.5)):
        if (x, y) in ((-10, 10.5), (17.5, -10.5)):
            put('tree-bed', x, y, .15, i)
            put('plant:molle-tree', x, y, .4, i, 0, (.9,)*3)
            continue
        put('square-bed', x, y, .1, (i % 4)*pi/2)
        put(('plant:canary-palm', 'plant:olive-tree', 'plant:molle-young')[i % 3], x+(.8 if i % 2 else -.6), y, .2, i, 0, (.85,)*3)
    for x in (-25, -17.5, 10, 17.5):
        put('iron-bench', x, -4.9, .15, pi)
        put('iron-bench', x+1, 4.9, .15)
    for x in (-29, -6.5, 6.5, 29):
        for y in (-5.5, 5.5, -18.5, 18.5):
            put('globe-lamp', x, y, .15, x+y)
    for i in range(5):  # what waits at the kerb
        put('extra:mototaxi', 8+i*3.1, 21.9, .05, pi/2)
    put('minibus', 32.6, 9, .05)
    put('minibus', 32.6, 2, .05)
    put('old-jeep', 32.4, -7, .05, .05)
    put('rack-pickup', -22, 22.4, .05, pi/2)
    put('rack-pickup', -32.8, -10, .05, pi)
    if fiesta:
        return
    kinds = ('blanket-market', 'umbrella-stall', 'blanket-market', 'cloth-stall', 'fish-blanket', 'food-table', 'blanket-market', 'beer-tent', 'cloth-stall', 'blanket-market')
    for i, k in enumerate(kinds):
        x = -27+i*4.0
        if abs(x) > 3:
            put(k, x, 17.4, .16, pi*(i % 2 == 0)+rng.normal(0, .05))
    for x, y, k, t in ((-5, 26.9, 'grill-cart', .3), (6.5, 26.6, 'balloon-seller', 0), (-7.5, 6.8, 'shoeshine-chair', .8), (7.5, -7.5, 'cargo-tricycle', 2.2), (-3.2, -14, 'umbrella-stall', .1), (4.5, -14, 'food-table', -.1), (27, -17, 'beer-tent', .1), (23, -17, 'beer-tent', -.05)):
        put(k, x, y, .16, t)


def street(put, a, c, high=-.05, broken=()):
    """Cobbles from a to c, 6 m wide, along x or along y."""
    (x0, y0), (x1, y1) = a, c
    along = abs(x1-x0) > abs(y1-y0)
    long = abs(x1-x0) if along else abs(y1-y0)
    n = round(long/6)
    for i in range(n):
        t = (i+.5)/n
        new = i in broken
        put('broken-street' if new else 'cobble-street', x0+(x1-x0)*t, y0+(y1-y0)*t, 0. if new else high, pi/2 if along else 0., 0., (1, long/n/6, 1))


def walk(put, x, y, turn, long):
    """A sidewalk before fronts that look along `turn`, from the same point as `front`. It is 3 m wide."""
    for u in np.arange(1.5, long, 3.):
        put('old:sidewalk', x+cos(turn)*u+sin(turn)*1.5, y+sin(turn)*u-cos(turn)*1.5, 0, turn)


def blocks(put):
    """The fronts of the square and the blocks behind them, from Pasaje Cuarto in the west to the Malecon at the river, and from Calle Primera to the Carretera del Valle."""
    rng = np.random.default_rng(21)
    # Streets. The ones along x stop at the ones along y.
    street(put, (-37.5, 24), (70.5, 24), broken=(8,))
    street(put, (-37.5, -24), (70.5, -24), broken=(1,))
    street(put, (-70, 0), (-37.5, 0))
    street(put, (-70, 36), (-37.5, 36))
    for y0, y1 in ((-69, -27), (-21, 21), (27, 69)):
        street(put, (34.5, y0), (34.5, y1))
        street(put, (-34.5, y0), (-34.5, y1))
        street(put, (73.5, y0), (73.5, y1))
    street(put, (-70, 72), (76.5, 72))
    # North: the church between two rows.
    front(put, -31.5, N, SOUTH, ('mud-house', 'brick-block', 'three-shops-house'))
    put('church-two-towers', 0, N+.6, .2)
    front(put, 10.5, N, SOUTH, ('balcony-house', 'arcade-timber', 'broken-house'))
    walk(put, -31.5, N, SOUTH, 63)
    # South: arcades, and the new town hall.
    front(put, 31.5, S_, NORTH, ('arcade-stone', 'arcade-stone', 'arcade-timber', 'brick-block', 'arcade-stone', 'three-shops-house', 'balcony-house', 'town-hall-new')[::-1])
    walk(put, 31.5, S_, NORTH, 63)
    # East: the old town hall.
    front(put, E, 18, WEST, ('balcony-house', 'town-hall', 'arcade-stone'))
    walk(put, E, 18, WEST, 36)
    front(put, 66, -18, EAST, some(rng, 36))
    walk(put, 66, -18, EAST, 36)
    # West: two rows, and between them Calle Tercera, which comes from the station.
    front(put, W, 6, EAST, ('arcade-stone', 'balcony-house', 'three-shops-house'))
    front(put, W, -36, EAST, ('brick-block', 'three-shops-house', 'arcade-stone', 'balcony-house'))
    walk(put, W, 3, EAST, 30)
    walk(put, W, -69, EAST, 66)
    front(put, W, -66, EAST, some(rng, 30))
    for y, long in ((6, 24), (-66, 60)):
        front(put, -67, y+long, WEST, some(rng, long))
    walk(put, -67, 30, WEST, 27)
    walk(put, -67, -3, WEST, 63)
    for y in np.arange(-50, 25, 11):  # the yards
        if abs(y) > 6:
            put(('plant:molle-young', 'plant:bougainvillea', 'plant:olive-tree')[int(abs(y)) % 3], -54.3, y, 0, y)
    for x in np.arange(-65.5, -41, 3.):  # the two sides of Calle Tercera
        put('old:sidewalk', x, 4.5, 0, SOUTH)
        put('old:sidewalk', x, -4.5, 0, NORTH)
    # North-west, between Calle Primera and Calle Segunda.
    front(put, W, 42, EAST, some(rng, 27))
    front(put, -67, 69, WEST, some(rng, 27))
    front(put, -50, 69, NORTH, ('mud-house',))
    for x in np.arange(-65.5, -41, 3.):
        put('old:sidewalk', x, 40.5, 0, SOUTH)
        put('old:sidewalk', x, 31.5, 0, NORTH)
    # North: the backs, and the yard of the church.
    front(put, -10.5, 69, NORTH, some(rng, 21))
    front(put, 31.5, 69, NORTH, some(rng, 21))
    front(put, -31.5, 59, WEST, some(rng, 18))
    front(put, 31.5, 41, EAST, some(rng, 18))
    for x in (-6.2, 6.2):
        put('atrium-wall', x, 68, 0)
    put('atrium-gate', 0, 67.6, 0, pi)
    put('chapel-cross', 9.6, 64.2, 0)
    for x, y in ((-11, 50), (-11.5, 62), (13, 55), (5, 65)):
        put('plant:molle-young', x, y, 0, x)
    # North-east: a corner shop and the theatre.
    put('corner-shop', E, N, .15, 0)
    put('old-theatre', 56, N, .15)
    walk(put, E, N, SOUTH, 30)
    front(put, E, 69, WEST, some(rng, 27))
    front(put, 66, 51, EAST, some(rng, 18))
    front(put, 57, 69, NORTH, some(rng, 6))
    walk(put, 66, 30, EAST, 39)
    # South-east and south.
    put('corner-shop', E, S_, .15, -pi/2)
    front(put, 66, S_, NORTH, ('mud-house', 'balcony-house'))
    walk(put, 70.5, S_, NORTH, 30)
    front(put, 66, -66, EAST, some(rng, 24))
    walk(put, 66, -69, EAST, 39)
    front(put, E, -42, WEST, some(rng, 15))
    front(put, 49.5, -66, SOUTH, ('mud-house',))
    front(put, -31.5, -66, SOUTH, some(rng, 63))
    walk(put, -31.5, -66, SOUTH, 63)
    front(put, -31.5, -42, WEST, some(rng, 12))
    front(put, 31.5, -54, EAST, some(rng, 12))
    for x in np.arange(-22, 24, 9):
        put(('plant:molle-young', 'plant:date-palm', 'plant:bougainvillea', 'plant:olive-tree')[int(abs(x)) % 4], x, -48.5+(x % 4), 0, x)
    for y0, y1 in ((-69, -27), (30, 69)):
        for y in np.arange(y0+1.5, y1, 3.):
            put('old:sidewalk', 39, y, 0, WEST)
    for x, y in ((-31.2, 27.6), (31.2, 27.6), (-31.2, -27.6), (31.2, -27.6), (-54, 4.9), (54, 27.6), (54, -27.6), (-38.2, 52), (38.2, 52), (-38.2, -50), (38.2, -50)):
        put('cable-knot', x, y, .1)
    # The Malecon: a wall to sit on over the river, trees, and boats' ropes.
    for y in np.arange(-66, 70, 6.):
        if y not in (24, -24, 0):
            put('atrium-wall', 78.3, y, -.2, pi/2)
    for i, y in enumerate(np.arange(-60, 70, 15.)):
        put(('plant:molle-tree', 'plant:canary-palm', 'plant:molle-young')[i % 3], 71.2, y+1.5, .05, y, 0, (.8,)*3)
        put('globe-lamp', 71.4, y-5, .1, y)
    put('iron-bench', 71.6, 4, .12, pi/2)
    put('iron-bench', 71.6, -9, .12, pi/2)
    put('grill-cart', 71.4, -27.5, .1, 1.4)
    put('fish-blanket', 76.5, -.5, .05, 1.5)


def block(put, x0, y0, x1, y1, rng, high=.1):
    """A plain block of houses round a yard, for the rest of the town."""
    wide, deep = x1-x0, y1-y0
    front(put, x0, y0, SOUTH, some(rng, wide), high)
    front(put, x1, y1, NORTH, some(rng, wide), high)
    if deep >= 24:
        front(put, x1, y0+9, EAST, some(rng, deep-18), high)
        front(put, x0, y1-9, WEST, some(rng, deep-18), high)
    for _ in range(2):
        put(('plant:molle-young', 'plant:olive-tree', 'plant:bougainvillea')[rng.integers(3)], rng.uniform(x0+11, x1-11), rng.uniform(y0+10, y1-10), high-.1, rng.uniform(0, 6))
