"""The fronts round the square: two town halls, arcades, old houses, shops, a broken house, a new block, a theatre, and the knot of cables at the corner."""
from math import cos, pi, sin

import numpy as np

from old import (COARSE, CURB, Build, bell, bucket, chair, clock, cloth_sheet, door, gas, heap, horn, leaves, meter, place, rail, roof, sack, sagging, shell, sides, sign, slope, solid, stool, under_eave, wall, warp, wavy,
                 window, flowers)


def shutter(b, x, z, w, h, kind='galv', deep=.25, open_=0.):
    """A roller shutter between two guides, with its box."""
    b.box((x-w/2-.1, x+w/2+.1), (deep+.4, deep+.45), (z, z+h), 'dark')
    lo = z+h*open_
    for q in np.arange(lo, z+h, .1):
        b.box((x-w/2, x+w/2), (deep, deep+.02), (q, q+.085), kind, shade=.92 if int(q*10) % 2 else 1.)
    for s in (-1, 1):
        b.box(sorted((x+s*w/2, x+s*(w/2-.06))), (deep-.05, deep+.05), (z, z+h), 'galv')
    b.box((x-w/2, x+w/2), (deep-.16, deep+.1), (z+h-.3, z+h), 'galv')


def posters(b, x0, x1, z, n=5, y=-.012):
    """Paper on the wall, torn."""
    texts = ('#d9d2bd|#8a2b25|GRAN BAILE|SÁBADO', '#cfc6b0|#2c4a70|SE ALQUILA', '#d8cba8|#3a3a3a|CLASES DE|QUECHUA', '#c9b98a|#7a2f4a|CIRCO|ÚLTIMOS DÍAS', '#d6d2c6|#2f6a48|AGUA SÍ|LITIO NO')
    for i in range(n):
        w, h = b.rng.uniform(.3, .45), b.rng.uniform(.4, .6)
        x = b.rng.uniform(x0, x1-w)
        zz = z+b.rng.uniform(-.25, .25)
        yy = y-.003*i
        b.board(texts[i % 5], (x, yy, zz), (x+w, yy, zz+b.rng.normal(0, .02)), (x, yy, zz+h))


def balcony(b, x0, x1, z, kind='door_green', deep=.95, roof_z=None):
    """A timber balcony on beams that come out of the wall."""
    for x in np.arange(x0+.12, x1, .7):
        b.box((x-.06, x+.06), (-deep, .1), (z-.2, z-.04), 'old_plank')
    b.box((x0, x1), (-deep, 0), (z-.04, z+.02), 'old_plank')
    for a, c in (((x0, -deep+.05), (x1, -deep+.05)), ((x0+.04, 0), (x0+.04, -deep+.05)), ((x1-.04, -deep+.05), (x1-.04, 0))):
        for h in (.12, .95):
            b.beam((*a, z+h), (*c, z+h), .07, kind)
        long = np.hypot(c[0]-a[0], c[1]-a[1])
        for t in np.linspace(0, 1, int(long/.15)+1):
            p = (a[0]+(c[0]-a[0])*t, a[1]+(c[1]-a[1])*t)
            b.rod((*p, z+.12), (*p, z+.95), .02, kind, 5)
    if roof_z:
        for x in np.linspace(x0+.06, x1-.06, max(2, round((x1-x0)/1.9)+1)):
            b.beam((x, -deep+.05, z), (x, -deep+.05, roof_z), .1, kind)
            for s in (-1, 1):
                if x0 < x+s*.3 < x1:
                    b.beam((x, -deep+.05, roof_z-.35), (x+s*.33, -deep+.05, roof_z-.03), .05, kind)


def pots(b, xs, y, z):
    for i, x in enumerate(xs):
        with place(b, x, y, z):
            b.lathe([(.09, 0), (.13, .2), (.11, .2), (.01, .16)], 'hollow', 10)
        flowers(b, x, y, z+.28, .14, 26, .035, (('petal_a',), ('petal_c',), ('petal_b',))[i % 3])


def house(b, w, deep, hi, kind, band, front, back_kind='mud_wall', rise=1.7, tiles='tile_roof', high=.9, over=.7, seed=0., patch=None, back=None, wd=.45):
    """An old house with its front on the street: walls, and a roof with the ridge along x."""
    shell(b, -w/2, w/2, 0, deep, -.3, hi, kind, front, band=band, high=high+.3, deep=wd, others=back_kind)
    roof(b, -w/2, w/2, 0, deep, hi, rise, tiles, over, back, seed, .03, patch, back_kind)


def town_hall():
    """The town hall of Vieja Las Flores, 21 x 10 m: seven arches of shade below, doors with balconies above, and a clock tower of 15 m with a siren, an antenna and the flag."""
    b = Build(1201)
    K, B, W = 'sky', 'band_blue', 'lime'
    G, H = 4.5, 8.2
    bays = np.arange(-9, 9.1, 3)
    wall(b, -10.5, 10.5, -.3, G, K, tuple((x, -.3, 2.25, 4.3, 'arch') for x in bays), .55, B, 1.3, back=True)
    for x in (-10.5, 10.5):
        with place(b, x, 1.5, 0, pi/2 if x > 0 else -pi/2):
            wall(b, -1.5, 1.5, -.3, G, K, ((0, -.3, 2.0, 4.1, 'arch'),), .5, B, 1.3, back=True)
    for x in np.r_[bays-1.5, 10.5]:
        b.box((x-.3, x+.3), (-.1, .1), (1.0, G), W)
        b.box((x-.37, x+.37), (-.16, .1), (-.3, 1.0), B)
    b.box((-10.5, 10.5), (-.3, 3), (-.3, .16), 'chess_red')
    b.quads([(-10.5, 3, G-.3), (10.5, 3, G-.3), (10.5, .3, G-.3), (-10.5, .3, G-.3)], 'old_plank', shade=.8)
    for x in np.arange(-10, 10.2, 1.0):
        b.box((x-.07, x+.07), (.4, 3), (G-.46, G-.3), 'old_plank')
    with place(b, 0, 3):
        wall(b, -10.5, 10.5, .1, G, 'lime', tuple((x, .16, 1.3, 2.7) for x in bays), .4, B, 1.2)
        for i, x in enumerate(bays):
            door(b, x, .16, 1.3, 2.7, 'door_blue', .2, ajar=.9 if i in (3, 5) else 0)
        for x, t in ((-7.5, '#274a78|#e9e2cf|REGISTRO CIVIL'), (-1.5, '#274a78|#e9e2cf|MESA DE PARTES'), (4.5, '#d9d2bd|#8a2b25|COLA AQUÍ')):
            b.board(t, (x-.55, -.02, 1.9), (x+.55, -.02, 1.9), (x-.55, -.02, 2.25))
        posters(b, 1.0, 2.0, 1.4, 4)
        for x in (-7.5, 1.5, 7.5):
            b.box((x-.07, x+.07), (-1.6, -1.46), (G-.75, G-.48), 'warm')
    for z, o in ((G, .22), (G+.25, .12)):
        b.box((-10.5-o, 10.5+o), (-o, .6), (z-.12, z+.14), W)
    ups = tuple((x, G+.45, 1.15, 2.5, 'arch') for x in bays)
    wall(b, -10.5, 10.5, G, H, K, ups, .45, trim=W)
    for i, x in enumerate(bays):
        window(b, x, G+.45, 1.15, 2.5, 'door_blue', .25, 'shutters' if i % 3 else 'panes')
        b.box((x-.85, x+.85), (-.45, 0), (G+.33, G+.45), W)
        rail(b, [(x-.8, 0, G+.45), (x-.8, -.42, G+.45), (x+.8, -.42, G+.45), (x+.8, 0, G+.45)], 'iron_black', .9, .2)
    for s in (-1, 1):
        with place(b, s*10.5, 5, 0, s*pi/2):
            wall(b, -5, 5, G, H, K, ((-2, G+.9, 1.0, 1.8), (2, G+.9, 1.0, 1.8)), .4)
            for x in (-2, 2):
                window(b, x, G+.9, 1.0, 1.8, 'door_blue', .2)
        with place(b, s*10.5, 6.5, 0, s*pi/2):
            wall(b, -3.5, 3.5, -.3, G, K, (), .4, B, 1.3)
    with place(b, 0, 10, 0, pi):
        wall(b, -10.5, 10.5, -.3, H, 'ochre', (), .4, 'mud_wall', 1.4)
    b.box((-10.75, 10.75), (-.3, .45), (H, H+.25), W)
    wall(b, -10.5, 10.5, H+.25, H+1.0, K, (), .3, back=True)
    for x in np.r_[bays-1.5, 10.5]:
        if abs(x) > 2:
            b.box((x-.22, x+.22), (-.05, .35), (H+.25, H+1.2), W)
    roof(b, -10.4, 10.4, .5, 10, H+.1, 1.9, 'zinc', .1, 'rust_sheet', ends=.1, gables=K, patch=((-7, .2, 2.6, .5, 'rust_sheet'), (5, .3, 2.2, .5, 'blue_sheet')))
    b.board('#d3cdbf|#1f3350|MUNICIPALIDAD DE VIEJA LAS FLORES', (-9.0, -.06, H+.33), (-2.0, -.06, H+.33), (-9.0, -.06, H+.9))
    b.board('#d3cdbf|#1f3350|CASA DEL PUEBLO   1922 · 2061', (2.0, -.06, H+.33), (9.0, -.06, H+.33), (2.0, -.06, H+.9))
    # Clock tower
    U = (-1.55, 1.55, -.12, 2.98)
    shell(b, *U, H+.25, 11.6, K, others=K)
    with place(b, 0, -.12):
        clock(b, 0, 10.5, .8, 5.2)
    with place(b, 1.55, 1.43, 0, pi/2):
        clock(b, 0, 10.5, .8, 8.7)
    b.box((-1.85, 1.85), (-.42, 3.28), (11.6, 11.85), W)
    arch = ((0, 12.1, 1.3, 1.9, 'arch'),)
    shell(b, -1.3, 1.3, .13, 2.73, 11.85, 14.3, K, arch, arch, arch, arch, deep=.4, back=True)
    b.box((-1.3, 1.3), (.13, 2.73), (11.8, 11.95), 'band_grey')
    bell(b, 0, 1.43, 13.5, .36, 1.1)
    b.box((-1.6, 1.6), (-.17, 3.03), (14.3, 14.5), W)
    q = [(-1.6, -.17), (1.6, -.17), (1.6, 3.03), (-1.6, 3.03)]
    for i in range(4):
        b.add([((*q[i], 14.5), (*q[(i+1) % 4], 14.5), (0, 1.43, 16.0))], 'tile_new')
    b.rod((0, 1.43, 15.9), (0, 1.43, 18.4), .03, 'galv', 6)
    u = np.linspace(0, 1, 9)
    for k, kind in enumerate(('petal_a', 'clean', 'petal_d')):
        g = np.array([[(.03+1.3*q, 1.43+.15*q*sin(q*7), 17.4+v*.28-.25*q+.05*sin(q*8)) for q in u] for v in (k, k+1)])
        b.sheet(g, kind, whole=True)
        b.sheet(g[:, ::-1]+(0, .006, 0), kind, whole=True)
    horn(b, -1.5, -.1, 12.1, -.4)
    horn(b, 1.5, -.1, 12.1, .4)
    for x in (-6, 7):
        b.rod((x, 5.3, H+1.8), (x, 5.3, H+5.5), .035, 'galv', 5)
    with place(b, 5.2, 5.3, H+2.2, tip=-.6, turn=.4):
        b.lathe([(.01, 0), (.35, .05), (.62, .2), (.66, .26)], 'galv', 16)
        b.lathe([(.65, .25), (.35, .07), (.01, .02)], 'clean', 16)
    under_eave(b, -10.4, 10.4, G-.25, -.14, 4)
    for x in (-10.0, 9.9):
        b.pipe([(x, -.15, H+.1), (x, -.15, .3)], .05, 'galv', 6)
    return b


def new_hall():
    """The town hall that they built when the old one cracked, 15 x 11 m: a white box that leans over its steps, letters, a ramp, and a mast with guy wires."""
    b = Build(1202)
    K = 'render_white'
    b.box((-7.5, 7.5), (1.5, 11), (-.3, .6), 'boards')
    for i in range(4):
        b.box((-3, 7.5), (.3+.3*i, 1.6), (-.3, .15*(i+1)), 'slab')
    b.extrude([(-7.5, 0), (-3.2, .6), (-3.2, -.3), (-7.5, -.3)], .3, 1.5, 'boards', axis='y')
    rail(b, [(-7.5, .35, .0), (-3.2, .35, .6)], 'galv', .9, 1.2)
    with place(b, 0, 2.6):
        wall(b, -7.5, 7.5, .6, 4.1, 'band_red', ((-4.5, .6, 4.5, 2.9), (1.5, .6, 3.2, 2.9), (5.6, 1.6, 2.2, 1.9)), .3)
        b.box((-6.8, -2.2), (.2, .24), (.6, 3.5), 'glass')
        b.box((5.6-1.1, 5.6+1.1), (.2, .24), (1.6, 3.5), 'glass')
        b.box((-.1, 3.1), (.8, .84), (.6, 3.5), 'dark')
        for x in np.arange(-6.75, -2.1, 1.1):
            b.beam((x, .17, .6), (x, .17, 3.5), .07, 'galv')
        b.box((1.5, 3.1), (.18, .22), (.6, 3.5), 'glass')
        b.box((-.1, 3.1), (.1, .2), (3.0, 3.1), 'galv')
        posters(b, 3.5, 4.4, 1.5, 4)
    for x in (-5.8, 0, 5.8):
        b.at(x, 1.9, .6).lathe([(.24, 0), (.24, 3.5)], K, 18)
    b.at()
    side = [(1.1, 4.1), (11, 4.1), (11, 8.0), (-.9, 9.4)]
    b.extrude(side, -7.5, 7.5, K)
    lean = lambda z: 1.1-(z-4.1)*2/5.3
    for z0, z1 in ((5.0, 5.9), (6.9, 7.8)):
        b.quads([(-6.9, lean(z0)-.02, z0), (3.0, lean(z0)-.02, z0), (3.0, lean(z1)-.02, z1), (-6.9, lean(z1)-.02, z1)], 'glass')
        for x in np.arange(-6.9, 3.1, 1.1):
            b.beam((x, lean(z0)-.04, z0), (x, lean(z1)-.04, z1), .06, 'galv')
        b.beam((-7.0, lean(z1)-.25, z1+.08), (3.1, lean(z1)-.25, z1+.08), .5, K, .08)
    b.quads([(3.9, lean(4.6)-.02, 4.6), (6.9, lean(4.6)-.02, 4.6), (6.9, lean(8.8)-.02, 8.8), (3.9, lean(8.8)-.02, 8.8)], 'band_blue')
    c = np.array([5.4, lean(6.9)-.06, 6.9])
    for i in range(10):  # a flower as a shield
        a = i*pi/5
        u = np.array([cos(a), -.37*sin(a), sin(a)*.93])
        v = np.array([-sin(a), -.37*cos(a), cos(a)*.93])
        b.quads([c+u*.25-v*.1, c+u*.8-v*.2, c+u*1.0, c+u*.8+v*.2], 'petal_b' if i % 2 else 'petal_a')
    b.box((-7.5, 7.5), (1.0, 1.2), (4.0, 4.15), 'band_red')
    with place(b, 0, 1.45):
        b.board('#b3372c|#f1ece0|MUNICIPALIDAD  ·  GOBIERNO LOCAL', (-4.5, -.4, 4.16), (4.5, -.4, 4.16), (-4.5, -.66, 4.82))
    for x in (-3.6, -1.2):
        b.box((x-.45, x+.45), (lean(6.3)-.45, lean(6.3)+.1), (6.0, 6.6), 'galv')
    b.box((-7.5, 7.5), (9.5, 11.02), (8, 8.02), K)
    b.quads([(-7.3, 1.0, 9.33), (7.3, 1.0, 9.33), (7.3, 10.8, 8.05), (-7.3, 10.8, 8.05)], 'rubber', shade=1.5)  # tar, patches and what stands on the roof
    for x, y, w in ((-5.5, 4, 2.6), (1.5, 7.5, 1.8)):
        z = 9.35-(y-1.0)*.131
        b.quads([(x, y, z), (x+w, y, z), (x+w, y+1.6, z-.21), (x, y+1.6, z-.21)], 'concrete')
    for x in (-5.5, -3.9):
        b.box((x, x+1.2), (7.6, 8.7), (8.3, 9.4), 'galv')
    b.at(1.2, 9.6, 8.1).lathe([(.55, 0), (.55, 1.2), (.2, 1.5), (.01, 1.5)], 'rubber', 16)
    b.at()
    for i in range(4):
        with place(b, -1.5+i*1.15, 4.2, 9.0, tip=.25):
            b.box((0, 1.05), (0, 1.7), (.1, .14), 'solar')
    M = (5.2, 8.2)
    for i in range(3):
        a = i*2*pi/3
        b.rod((M[0]+.25*cos(a), M[1]+.25*sin(a), 8.2), (M[0]+.25*cos(a), M[1]+.25*sin(a), 20), .025, 'red', 5)
        c_ = (i+1)*2*pi/3
        for z in np.arange(8.4, 19.8, .7):
            b.rod((M[0]+.25*cos(a), M[1]+.25*sin(a), z), (M[0]+.25*cos(c_), M[1]+.25*sin(c_), z+.7), .012, 'clean', 4)
        b.rod((M[0]+.2*cos(a), M[1]+.2*sin(a), 18), (M[0]+4.5*cos(a)*(.5 if i == 0 else 1), M[1]+3*sin(a), 8.3), .01, 'galv', 3)
    b.at(M[0], M[1], 20).lathe([(.1, 0), (.1, .25), (.01, .3)], 'red', 8)
    b.at()
    for x, k in ((-6.3, 'petal_d'), (-5.5, 'petal_a')):
        b.rod((x, -.6, 0), (x, -.6, 6.5), .03, 'clean', 6)
        g = np.array([[(x+.03+.5*q*.9, -.6+.1*q*sin(q*6), 5.4+v-.7*q) for q in np.linspace(0, 1, 7)] for v in (0, .9)])
        b.sheet(g, k, whole=True)
        b.sheet(g[:, ::-1]+(0, .006, 0), k, whole=True)
    return b


def arcade_stone():
    """A house on the square with an arcade, 6 x 9 m: two arches on thick piers, a shop in the shade, rooms above, and a roof of old tiles. Put them side by side."""
    b = Build(1203)
    K, B = 'rose', 'band_red'
    G, H = 4.1, 7.2
    wall(b, -3, 3, -.3, G, K, ((-1.5, -.3, 2.3, 3.8, 'arch'), (1.5, -.3, 2.3, 3.8, 'arch')), .55, B, 1.2, back=True)
    for x in (-3, 0, 3):
        b.box((max(-3, x-.42), min(3, x+.42)), (-.08, .6), (-.3, .45), 'stone_cut')
        b.box((max(-3, x-.38), min(3, x+.38)), (-.05, .58), (2.3, 2.42), 'lime')
    b.box((-3, 3), (-.3, 3), (-.3, .16), 'chess_red')
    b.quads([(-3, 3, G-.3), (3, 3, G-.3), (3, .3, G-.3), (-3, .3, G-.3)], 'old_plank', shade=.8)
    for x in np.arange(-2.7, 3, .9):
        b.box((x-.07, x+.07), (.4, 3), (G-.46, G-.3), 'old_plank')
    with place(b, 0, 3):
        wall(b, -3, 3, .1, G, 'ochre', ((-1.6, .16, 1.9, 2.7), (1.5, .16, 1.3, 2.7)), .35, B, 1.0)
        b.box((-2.6, -.6), (1.4, 1.45), (.16, 2.9), 'dark')
        for z in (.9, 1.5, 2.1):
            b.box((-2.5, -.7), (.9, 1.2), (z, z+.04), 'plywood')
            for i in range(11):
                b.box((-2.45+i*.16, -2.34+i*.16), (.92, 1.1), (z+.04, z+.04+b.rng.uniform(.14, .32)), ('petal_b', 'red_plastic', 'blue_plastic', 'clean', 'lettuce', 'orange_fruit')[b.rng.integers(6)])
        b.box((-2.4, -.9), (-.5, .1), (.16, 1.0), 'stall_blue' if 'stall_blue' in solid.MATERIALS else 'blue')
        b.box((-2.3, -1.0), (-.45, .05), (1.0, 1.2), 'clear')
        b.box((-1.66, -1.54), (-.2, -.1), (2.75, 2.9), 'warm')
        door(b, 1.5, .16, 1.3, 2.7, 'door_green', .2)
        sign(b, '#8a2b25|#f2e6c4|BAZAR LA ECONÓMICA', -1.55, 2.95, 2.4, .5)
        posters(b, 2.2, 2.9, 1.4, 3)
        meter(b, .35, 1.2)
    with place(b, 2.2, 1.2, .16):
        stool(b, 0, 0)
        b.box((-.3, .3), (.3, .8), (0, .7), 'plywood')
        heap(b, 0, .55, .7, .22, 'orange_fruit', 22, .04)
    b.box((-3, 3), (-.15, .5), (G-.05, G+.18), 'lime')
    wall(b, -3, 3, G, H, K, ((-1.5, G+.2, 1.1, 2.3), (1.5, G+.2, 1.1, 2.3)), .4)
    for x in (-1.5, 1.5):
        window(b, x, G+.2, 1.1, 2.3, 'door_green', .2, 'shutters' if x > 0 else 'panes')
        b.box((x-.8, x+.8), (-.5, 0), (G+.1, G+.2), 'stone_cut')
        rail(b, [(x-.75, 0, G+.2), (x-.75, -.46, G+.2), (x+.75, -.46, G+.2), (x+.75, 0, G+.2)], 'iron_black', .9, .2)
    pots(b, (-1.9, -1.2), -.3, G+.2)
    for s in (-1, 1):
        with place(b, s*3, 6, 0, s*pi/2):
            wall(b, -3, 3, -.3, H, 'mud_wall', (), .4)
        with place(b, s*3, 1.5, 0, s*pi/2):
            wall(b, -1.5, 1.5, G-.3, H, 'old_lime', (), .4)
    with place(b, 0, 9, 0, pi):
        wall(b, -3, 3, -.3, H, 'mud_wall', ((1, 1.2, 1.0, 1.2),), .4)
        window(b, 1, 1.2, 1.0, 1.2)
    roof(b, -3, 3, 0, 9, H, 2.1, 'tile_roof', .75, seed=.4, ends=.03, patch=((.5, .3, 1.5, .3, 'zinc'),), gables='mud_wall')
    under_eave(b, -3, 3, H-.2, -.08, 3)
    return b


def arcade_timber():
    """A low house with a walk under its eaves, 6 x 8 m: red posts on stone feet, a step of brick, a window with a cage, and a place to have a shirt mended."""
    b = Build(1204)
    H = 3.4
    with place(b, 0, 2.6):
        wall(b, -3, 3, -.3, H+.5, 'ochre', ((-1.9, .3, 1.2, 2.4), (1.2, 1.0, 1.3, 1.7)), .5, 'band_ochre', 1.3)
        door(b, -1.9, .3, 1.2, 2.4, 'door_red', .25, ajar=1.0)
        window(b, 1.2, 1.0, 1.3, 1.7, 'door_red', .3, 'panes')
        for a in np.linspace(.6, 1.8, 9):
            b.rod((a, -.22, .95), (a, -.22, 2.75), .014, 'iron_black', 4)
        for z in (.95, 2.75):
            b.box((.52, 1.88), (-.25, 0), (z-.03, z+.03), 'old_plank')
        b.board('#c79a4b|#5a2a22|COSTURAS  ·  SE ARREGLA ROPA', (-1.1, -.01, 2.9), (2.7, -.01, 2.9), (-1.1, -.01, 3.35))
        meter(b, -.6, 1.3)
    b.box((-3, 3), (-.1, 2.7), (-.3, .3), 'brick')
    b.box((-3, 3), (-.45, -.1), (-.3, .14), 'stone_cut')
    for x in (-2.85, -.95, .95, 2.85):
        b.at(x, .15, .3).lathe([(.2, 0), (.2, .3), (.14, .36)], 'stone_cut', 10)
        b.at()
        b.beam((x, .15, .6), (x, .15, H-.3), .17, 'door_red')
        b.beam((x-.55, .15, H-.3), (x+.55, .15, H-.3), .15, 'door_red', .14)
    b.beam((-3, .15, H-.16), (3, .15, H-.16), .18, 'door_red')
    for s in (-1, 1):
        with place(b, s*3, 5.3, 0, s*pi/2):
            wall(b, -2.7, 2.7, -.3, H, 'mud_wall', (), .4)
    with place(b, 0, 8, 0, pi):
        wall(b, -3, 3, -.3, H, 'mud_wall', (), .4)
    roof(b, -3, 3, .1, 8, H, 2.0, 'tile_roof', .6, 'rust_sheet', .8, .03, gables='mud_wall')
    # The sewing machine in the shade.
    with place(b, 1.1, 1.5, .3):
        b.box((-.5, .5), (-.25, .25), (.68, .73), 'old_plank')
        for x in (-.42, .42):
            b.beam((x, 0, 0), (x, 0, .68), .05, 'iron_black')
            b.beam((x, -.2, .02), (x, .2, .02), .05, 'iron_black')
        b.box((-.05, .28), (-.06, .06), (.73, .78), 'iron_black')
        b.box((.18, .28), (-.05, .05), (.78, 1.0), 'iron_black')
        b.box((-.12, .28), (-.045, .045), (.97, 1.05), 'iron_black')
        b.beam((-.08, 0, .97), (-.08, 0, .78), .04, 'iron_black')
        chair(b, 0, .65, 0, 0, 'white_plastic')
        for i, k in enumerate(('cloth_b', 'cloth_d', 'cloth_c')):
            b.box((-.45, -.18), (-.18, .18), (.73+i*.05, .77+i*.05), k)
    b.rod((-.9, 1.9, 2.3), (2.8, 1.9, 2.3), .012, 'galv', 4)
    for i in range(8):
        x = 1.9+i*.11
        q = [(x, 1.7, 1.45), (x, 2.1, 1.45), (x, 2.05, 2.28), (x, 1.75, 2.28)]
        k = ('cloth_a', 'cloth_b', 'cloth_c', 'cloth_d', 'cloth_e')[i % 5]
        b.quads(q, k)
        b.quads([(a+.01, c, e) for a, c, e in q[::-1]], k)
    return b


def balcony_house():
    """A house of two floors with a long timber balcony, 9 x 8 m: blue below its band, doors of different heights, a bar that painted its name on the wall, flowers and washing."""
    b = Build(1205)
    G, H = 3.3, 6.1
    front = ((-3.3, -.05, 1.2, 2.5), (-1.1, .9, 1.0, 1.5), (1.2, -.05, 1.3, 2.7), (3.4, -.05, 1.1, 2.4), (-3.2, G, 1.0, 2.2), (-.6, G, 1.0, 2.2), (2.2, G, 1.0, 2.2))
    house(b, 9, 8, H, 'lime', 'band_green', front, over=1.15, rise=1.9, seed=.2, patch=((2.0, .25, 2.0, .35, 'rust_sheet'),), back='rust_sheet')
    door(b, -3.3, -.05, 1.2, 2.5, 'door_green', .2)
    window(b, -1.1, .9, 1.0, 1.5, 'door_green', .25, 'grille')
    door(b, 1.2, -.05, 1.3, 2.7, 'door_green', .2, ajar=1.2)
    door(b, 3.4, -.05, 1.1, 2.4, 'door_brown', .2)
    for x in (-3.2, -.6, 2.2):
        door(b, x, G, 1.0, 2.2, 'door_green', .2, ajar=.7 if x > 2 else 0)
    balcony(b, -4.3, 4.3, G, 'door_green', 1.0, H-.42)
    pots(b, (-3.9, -2.2, .5, 1.2, 3.6), -.86, G+.02)
    living_ = __import__('living')
    living_.washing(b, -2.3, .9, -.75, G+1.95)
    b.board('#d3cdbf|#274a78|BAR EL OLVIDO', (-.35, -.012, 2.75), (2.9, -.012, 2.75), (-.35, -.012, 3.05))
    b.board('#c79a4b|#5a2a22|CERVEZA|PUQUINA', (1.98, -.012, 1.05), (2.72, -.012, 1.05), (1.98, -.012, 1.95))
    b.board('#b3372c|#f2e6c4|HOSTAL  CAMAS  AGUA CALIENTE', (-4.2, -1.03, G+.2), (-1.8, -1.03, G+.2), (-4.2, -1.03, G+.95))
    meter(b, -2.2, 1.1)
    under_eave(b, -4.4, 4.4, G-.28, -.05, 3)
    for i in range(3):
        with place(b, 2.3+i*.33, -.45, 0):
            b.box((-.15, .15), (-.15, .15), (0, .28*(1+(i == 1))), ('red_plastic', 'blue_plastic', 'petal_b')[i])
    chair(b, .1, -.7, 0, .4, 'red_plastic')
    b.at(-4.35, 0, 0)
    b.at()
    return b


def mud_house():
    """A house of one floor that nobody has painted for years, 6 x 8 m: half of its plaster is down, a cement patch, a blue door, an old election, and a cactus on the roof."""
    b = Build(1206)
    H = 3.5
    house(b, 6, 8, H, 'old_lime', 'mud_wall', ((-1.6, -.05, 1.2, 2.3), (1.3, 1.0, .9, 1.1)), high=1.35, rise=1.6, seed=.6, over=.65, patch=((-2.5, .4, 1.4, .4, 'zinc'),), wd=.55)
    door(b, -1.6, -.05, 1.2, 2.3, 'door_blue', .3)
    window(b, 1.3, 1.0, .9, 1.1, 'door_blue', .35)
    for x, w in ((-1.6, 1.7), (1.3, 1.4)):
        b.box((x-w/2, x+w/2), (-.03, .3), (2.25 if x < 0 else 2.1, 2.42 if x < 0 else 2.25), 'old_plank')
    b.box((2.15, 2.95), (-.02, .05), (-.2, .95), 'concrete')
    b.box((1.7, 2.6), (-.015, .05), (.6, 1.3), 'concrete')
    b.board('#cdc6b6|#a85a52|VOTE POR|MAMANI', (-.6, -.01, 1.6), (.65, -.01, 1.6), (-.6, -.01, 2.6))
    meter(b, -2.7, 1.1)
    leaves(b, [(2.0, 2.2, 4.55)], 40, .2, .1)
    for i in range(5):
        b.at(1.0+.12*i, 2.4, 4.45, tip=.1*i-.2, roll=.15*i-.3).lathe([(.05, 0), (.055, .35), (.01, .5+.05*i)], 'lettuce', 7)
    b.at()
    b.rocks([(x, 1.6+b.rng.normal(0, .4), 4.35, .22) for x in (-2.3, -1.7, -1.3)], 'rock')
    b.extrude([(0, -.3), (-.42, -.3), (-.42, .4), (0, .44)], .3, 2.3, 'mud_wall')
    b.rocks([(b.rng.uniform(-3, 3), -.15-b.rng.uniform(0, .25), 0, b.rng.uniform(.04, .15)) for _ in range(22)], 'slope')
    warp(b, lambda p: np.stack([p[:, 0], p[:, 1]+.025*np.clip(p[:, 2], 0, 4)*(p[:, 1] < .7), p[:, 2]], 1))
    return b


def three_shops():
    """One old house cut into three shops, 9 x 8 m: under one roof there are three colours, three signs and three trades. Gas, pots and copies stand on the sidewalk."""
    b = Build(1207)
    H = 4.0
    parts = ((-4.5, -1.5, 'mint', 'band_red', -3.0, 1.5, 2.7), (-1.5, 1.5, 'ochre', 'band_blue', 0., 1.9, 2.6), (1.5, 4.5, 'rose', 'band_green', 3.0, 1.4, 2.8))
    for x0, x1, k, band, x, w, h in parts:
        wall(b, x0, x1, -.3, H, k, ((x, -.05, w, h),), .45, band, 1.3)
    shell(b, -4.5, 4.5, 0, 8, -.3, H, 'mud_wall', skip=('front',))
    roof(b, -4.5, 4.5, 0, 8, H, 1.8, 'tile_roof', .75, seed=.9, ends=.03, gables='mud_wall', patch=((-1.2, .2, 1.8, .5, 'blue_sheet'),))
    door(b, -3.0, -.05, 1.5, 2.7, 'door_red', .2, ajar=1.3)
    shutter(b, 0, -.05, 1.9, 2.6, 'show_green', .2, .55)
    door(b, 3.0, -.05, 1.4, 2.8, 'door_brown', .2, ajar=1.1)
    for i, z in enumerate((.5, 1.0)):
        b.box((-.9, .9), (.35, .6), (z, z+.04), 'plywood')
        for q in range(9):
            b.box((-.85+q*.19, -.72+q*.19), (.38, .52), (z+.04, z+.04+b.rng.uniform(.14, .36)), ('petal_b', 'red_plastic', 'blue_plastic', 'clean', 'lettuce')[b.rng.integers(5)])
    sign(b, '#274a78|#f0e8d2|BOTICA SAN PEDRO', -3.0, 2.85, 2.5, .55)
    sign(b, '#b98f2c|#2a2622|FERRETERÍA EL TORNILLO', 0, 2.8, 2.7, .6)
    sign(b, '#8a2b4a|#f5ead0|COPIAS · INTERNET · CHIPS', 3.0, 2.95, 2.6, .5)
    for x, t in ((-4.15, '#d9d2bd|#274a78|I|N|Y|E|C'), (-1.85, '#d9d2bd|#8a2b25|2|4|H')):
        b.box((x-.16, x+.16), (-.05, 0), (.9, 2.5), 'old_plank')
        b.board(t, (x-.15, -.056, .9), (x+.15, -.056, .9), (x-.15, -.056, 2.5))
    b.board('#c08878|#3f2a5a|FOTO|CARNET', (3.85, -.012, 1.2), (4.42, -.012, 1.2), (3.85, -.012, 2.1))
    for x in (.98, 1.25):
        gas(b, x+.15, -.35)
    for i, (x, k) in enumerate(((-.95, 'galv'), (-.6, 'blue_plastic'), (-.3, 'red_plastic'))):
        bucket(b, x, -.4, 0, k, .15, .3)
    b.box((2.0, 2.35), (-.3, -.25), (0, .9), 'clean')
    b.board('#e0d8c2|#b3372c|COPIAS|0.10', (2.0, -.31, .1), (2.35, -.31, .1), (2.0, -.31, .88))
    sack(b, -2.0, -.35)
    for x in (-1.5, 1.5):
        meter(b, x+.25 if x < 0 else x-.3, 1.5)
    under_eave(b, -4.5, 4.5, H-.3, -.05, 4)
    return b


def corner_shop():
    """A corner house of two floors, 9 x 9 m, with its corner cut off for the door, at -x and -y. Yellow, with a painted advert, a balcony that turns the corner, and a roof with a hip."""
    b = Build(1208)
    G, H, W = 3.6, 6.7, 9.
    c = 1.9
    K, B = 'ochre', 'band_blue'
    with place(b, W/2+c/2, 0):
        L = (W-c)/2
        wall(b, -L, L, -.3, H, K, ((-1.7, -.05, 1.4, 2.7), (1.7, .9, 1.1, 1.6), (-1.7, G+.2, 1.0, 2.1), (1.7, G+.2, 1.0, 2.1)), .45, B, 1.4)
        door(b, -1.7, -.05, 1.4, 2.7, 'door_blue', .2, ajar=1.2)
        window(b, 1.7, .9, 1.1, 1.6, 'door_blue', .2, 'grille')
        for x in (-1.7, 1.7):
            window(b, x, G+.2, 1.0, 2.1, 'door_blue', .2)
        b.board('#c79a4b|#1f3d7a|GASEOSAS|SOL DE TACNA', (.0-.85, -.012, 1.15), (.0+1.0, -.012, 1.15), (.0-.85, -.012, 2.2))
        meter(b, 2.9, 1.2)
    with place(b, 0, W/2+c/2, 0, -pi/2):
        L = (W-c)/2
        wall(b, -L, L, -.3, H, K, ((-1.5, .9, 1.1, 1.6), (1.6, -.05, 1.2, 2.5), (-1.5, G+.2, 1.0, 2.1), (1.6, G+.2, 1.0, 2.1)), .45, B, 1.4)
        window(b, -1.5, .9, 1.1, 1.6, 'door_blue', .2, 'grille')
        door(b, 1.6, -.05, 1.2, 2.5, 'door_blue', .2)
        for x in (-1.5, 1.6):
            window(b, x, G+.2, 1.0, 2.1, 'door_blue', .2)
        posters(b, -.6, .8, 1.5, 5)
    f = c*2**.5/2
    with place(b, c/2, c/2, 0, -pi/4):
        wall(b, -f, f, -.3, H, K, ((0, -.05, 1.4, 2.8), (0, G+.2, 1.0, 2.1)), .45, B, 1.4)
        door(b, 0, -.05, 1.4, 2.8, 'door_blue', .2, ajar=1.3)
        window(b, 0, G+.2, 1.0, 2.1, 'door_blue', .2)
        sign(b, '#1f3d7a|#f5e7b8|ABARROTES DOÑA ELSA', 0, 2.9, 2.5, .5)
        b.box((-.06, .06), (-.3, -.18), (2.75, 2.88), 'warm')
    for x, y, t, L in ((W, W/2, pi/2, W/2), (W/2, W, pi, W/2)):
        with place(b, x, y, 0, t):
            wall(b, -L, L, -.3, H, 'mud_wall', (), .4)
    b.at()
    # A balcony round the corner.
    o = .85
    line = [(4.6, -o), (c-.35, -o), (-o, c-.35), (-o, 4.6)]
    inner = [(4.6, 0), (c, 0), (0, c), (0, 4.6)]
    for (p, q), (i, j) in zip(zip(line, line[1:]), zip(inner, inner[1:])):
        b.quads([(*p, G+.15), (*i, G+.15), (*j, G+.15), (*q, G+.15)], 'old_plank')
        b.quads([(*q, G+.03), (*j, G+.03), (*i, G+.03), (*p, G+.03)], 'old_plank', shade=.6)
        b.quads([(*q, G+.03), (*p, G+.03), (*p, G+.15), (*q, G+.15)], 'door_blue')
    rail(b, [(4.6, 0, G+.15), *[(*p, G+.15) for p in line], (0, 4.6, G+.15)], 'door_blue', .95, .16)
    for p in line:
        b.beam((*p, G+.1), (*p, H-.3), .1, 'door_blue')
    # A roof with a hip over the corner.
    e = 1.05
    top, z = 2.0, H
    A, C, D, E, F_ = (c-.45, -e), (-e, c-.45), (-e, W+.05), (W+.05, W+.05), (W+.05, -e)
    P, Q, R = (W/2, W/2), (W+.05, W/2), (W/2, W+.05)
    up = lambda p, h: (*p, h)
    lo = z-.35
    for poly in ([up(A, lo), up(F_, lo), up(Q, z+top), up(P, z+top)], [up(C, lo), up(A, lo), up(P, z+top)], [up(D, lo), up(C, lo), up(P, z+top), up(R, z+top)], [up(E, lo+.3), up(R, z+top), up(P, z+top), up(Q, z+top)]):
        p = np.array(poly)
        for k in range(1, len(p)-1):
            t = np.array([p[0], p[k], p[k+1]])
            edge = p[1]-p[0]
            u = edge/np.linalg.norm(edge)
            nrm = np.cross(u, p[-1]-p[0])
            v = np.cross(nrm/np.linalg.norm(nrm), u)
            uv = np.stack([(t-p[0])@u/4.8, -(t-p[0])@v/4.8], 1)
            b.add([t], 'tile_roof', uv=[uv])
            b.add([t[::-1]-(0, 0, .1)], 'old_plank', shade=.55)
    b.add([((W, 0, H), (W, W, H), (W, W/2, H+top-.05)), ((W, W, H), (0, W, H), (W/2, W, H+top-.05))], 'mud_wall')
    for p, q in ((A, P), (C, P)):
        b.rod(up(p, lo+.05), up(P, z+top+.05), .11, 'tile_roof', 7)
    b.rod(up(P, z+top+.04), up(Q, z+top+.04), .11, 'tile_roof', 7)
    b.rod(up(P, z+top+.04), up(R, z+top+.04), .11, 'tile_roof', 7)
    for i, (x, y) in enumerate(((6.6, -.5), (7.1, -.5), (7.7, -.5))):
        sack(b, x, y, 0, .22, .5, 'cloth_a', ('maize', 'potato', 'chilli')[i])
    stool(b, 3.0, -.7)
    gas(b, 4.9, -.35)
    return b


def broken_house():
    """A house that nobody can agree about, 6 x 8 m: the earthquake took its roof and half of its front. There are beams, rubble, a fig that grows inside, a tarp, and a sign that it is for sale."""
    b, n = Build(1209), wavy(81)
    def ragged(x0, x1, f, kind, band, holes=()):
        xs = np.linspace(x0, x1, int((x1-x0)*3)+1)
        d = .5
        for a, c in zip(xs, xs[1:]):
            m = (a+c)/2
            spans = [(-.3, None)]
            for hx, hz, w, h in holes:
                if abs(m-hx) < w/2:
                    spans = [(-.3, hz), (hz+h, None)] if hz > 0 else [(h, None)]
            for z0, z1 in spans:
                p, q = (f(a), f(c)) if z1 is None else (z1, z1)
                if min(p, q) < z0+.05:
                    continue
                cut = 1.25
                for lo, up_, k in ((z0, min(cut, p, q), band), (max(z0, cut), None, kind)):
                    h0, h1 = (p, q) if up_ is None else (up_, up_)
                    if min(h0, h1) <= lo+.01:
                        continue
                    b.quads([(a, 0, lo), (c, 0, lo), (c, 0, h1), (a, 0, h0)], k)
                    b.quads([(c, d, lo), (a, d, lo), (a, d, h0), (c, d, h1)], 'mud_wall', shade=.9)
                b.quads([(a, 0, p), (c, 0, q), (c, d/2, q+.09), (a, d/2, p+.09)], 'mud_wall')
                b.quads([(a, d/2, p+.09), (c, d/2, q+.09), (c, d, q), (a, d, p)], 'mud_wall')
                b.quads([(a, d, z0), (a, 0, z0), (a, 0, p), (a, d, p)], 'mud_wall', shade=.85)
                b.quads([(c, 0, z0), (c, d, z0), (c, d, q), (c, 0, q)], 'mud_wall', shade=.85)
                if z0 > 0:
                    b.quads([(a, 0, z0), (a, d, z0), (c, d, z0), (c, 0, z0)], 'mud_wall', shade=.6)
    ragged(-2.97, 2.97, lambda x: 3.6-2.5/(1+np.exp(-(x-1.0)*2.3))+.5*(n(x/3, .2)-.5), 'teal_wall', 'band_red', ((-1.7, -.3, 1.1, 2.6), (.1, 1.0, .9, 1.2)))
    b.box((-2.3, -1.1), (-.03, .3), (2.28, 2.44), 'old_plank')
    b.box((-.5, .75), (-.03, .3), (2.18, 2.32), 'old_plank')
    for i in range(4):
        with place(b, -1.7, .22, .35+i*.5, roll=(-.08, .06, -.03, .1)[i]):
            b.box((-.62, .62), (-.02, .02), (-.1, .1), 'plywood' if i % 2 else 'old_plank')
    window(b, .1, 1.0, .9, 1.2, 'old_plank', .3, 'grille', 'dark')
    for s in (-1, 1):
        with place(b, s*3, 4, 0, s*pi/2):
            ragged(-3.97, 3.97, lambda u: 3.5+(1.1*(1-abs(u)/4) if s < 0 else -.9*n(u/8, .7)), 'mud_wall', 'mud_wall')
    with place(b, 0, 8, 0, pi):
        ragged(-2.97, 2.97, lambda u: 3.1+.8*(n(u/5, .4)-.5), 'mud_wall', 'mud_wall', ((1.0, 1.0, .9, 1.1),))
    for i, y in enumerate((2.2, 3.7, 5.3)):
        b.beam((-2.8, y, 3.4), (2.7, y+.3*i, 2.7 if i else .4), .17, 'old_plank')
    b.beam((-2.7, 4.0, 4.5), (1.0, 4.1, 4.2), .15, 'old_plank')
    slope(b, -3.0, -1.3, -.55, 3.25, 4.0, 4.65, 'tile_roof', .22, .3)
    b.land(np.linspace(-2.5, 2.5, 15), np.linspace(.5, 7.5, 17), lambda x, y: .1+.9*np.exp(-((x-1.6)/1.3)**2-((y-1.2)/1.6)**2)+.25*n(x/4, y/6), 'mud')
    b.rocks([(b.rng.normal(1.8, .8), b.rng.uniform(-.9, 1.6), .15+.4*b.rng.random(), b.rng.uniform(.1, .45)) for _ in range(60)], 'slope')
    for _ in range(30):
        with place(b, b.rng.normal(1.5, .9), b.rng.uniform(-.9, 2), .1+.5*b.rng.random(), b.rng.uniform(0, 6), b.rng.normal(0, .6)):
            b.box((-.17, .17), (-.08, .08), (-.01, .02), 'tile_new')
    b.pipe([(1.0, 5.2, .2), (1.2, 5.0, 1.6), (.9, 4.7, 3.0), (1.2, 4.5, 4.0)], [.14, .11, .08, .04], 'old_plank', 8)
    for p in ((.9, 4.7, 3.1), (1.3, 4.5, 4.0), (.5, 4.8, 3.9), (1.7, 4.9, 3.3), (1.0, 4.3, 4.6)):
        b.pipe([(1.0, 4.75, 2.6), p], [.06, .02], 'old_plank', 5)
    leaves(b, [(.9, 4.7, 3.3), (1.3, 4.5, 4.2), (.5, 4.8, 4.0), (1.7, 4.9, 3.5), (1.0, 4.3, 4.7)], 1100, .28, .5)
    leaves(b, [(x, -.1, .1) for x in (-2.8, .8, 2.4)], 160, .16, .14)
    cloth_sheet(b, ((1.4, -.1, 1.5), (3.0, -.1, 1.2), (2.9, 1.6, 1.9), (1.5, 1.6, 2.2)), 'tarp', .25)
    b.board('#d9d2bd|#8a2b25|SE VENDE|NO SE VENDE', (-.95, -.02, 2.45), (.65, -.02, 2.45), (-.95, -.02, 3.0))
    return b


def brick_block():
    """The new house beside the old one, 6 x 9 m and five floors: tiles and a balcony in front, raw brick on all other sides, and steel bars for the floor that will come."""
    b = Build(1210)
    F = 2.85
    rng = b.rng
    for k in range(5):
        z = k*F
        fk = 'tile_white' if k in (1, 2) else 'hollow' if k > 2 else 'show_gold'
        holes = ((-1.4, 0 if k else -.05, 2.3, 2.4), (1.7, .0 if k else -.05, 1.3, 2.3)) if not k else ((-1.3, z+.9, 1.9, 1.35), (1.55, z+.02, 1.1, 2.2))
        y = 0 if not k else -.7
        with place(b, 0, y):
            wall(b, -3, 3, z-(.3 if not k else 0), z+F-.2, fk, holes, .2)
            if k:
                if k < 4:
                    window(b, -1.3, z+.9, 1.9, 1.35, 'clean', .08, pane='show_glass' if k < 3 else 'glass')
                    door(b, 1.55, z+.02, 1.1, 2.2, 'clean', .08, 1)
                else:
                    b.box((-2.4, -.2), (.3, .35), (z+.8, z+2.4), 'tarp')
        with place(b, 0, y):
            b.box((-3.02, 3.02), (-.02, .3), (z+F-.2, z+F), 'boards')
        for s in (-1, 1):
            with place(b, s*3, (9+y)/2, 0, s*pi/2):
                L = (9-y)/2
                wall(b, -L, L, z-(.3 if not k else 0), z+F-.2, 'hollow', ((1, z+1.0, .8, .9),) if k == 2 and s > 0 else (), .2)
                if k == 2 and s > 0:
                    window(b, 1, z+1.0, .8, .9, 'clean', .1)
                b.box((-L, L), (-.02, .2), (z+F-.2, z+F), 'boards')
                for u in (-L+.16, 0, L-.16):
                    b.box((u-.13, u+.13), (-.025, .2), (z-.1, z+F), 'boards')
        with place(b, 0, 9, 0, pi):
            wall(b, -3, 3, z-(.3 if not k else 0), z+F, 'hollow', ((0, z+1.0, 1.2, 1.1),), .2)
            window(b, 0, z+1.0, 1.2, 1.1, 'clean', .1)
        if 0 < k < 4:
            b.box((-3, 3), (-1.5, -.6), (z-.14, z), 'boards')
            if k < 3:
                rail(b, [(-2.95, -.7, z), (-2.95, -1.45, z), (2.95, -1.45, z), (2.95, -.7, z)], 'galv', .95, .3)
            else:
                b.box((-3, 3), (-1.5, -1.36), (z, z+.9), 'hollow')
    Z = 5*F
    b.box((-3, 3), (-.7, 9), (Z-.15, Z), 'boards')
    for x in (-2.87, 0, 2.87):
        for y in (-.55, 4.2, 8.85):
            b.box((x-.13, x+.13), (y-.13, y+.13), (Z, Z+.5), 'boards')
            for i in (-.08, .08):
                for j in (-.08, .08):
                    b.rod((x+i, y+j, Z+.4), (x+i*1.8, y+j, Z+1.3+rng.uniform(0, .5)), .012, 'iron', 4)
    with place(b, 1.4, 6.5, Z):
        for x in (-.5, .5):
            for y in (-.5, .5):
                b.beam((x, y, 0), (x, y, 1.3), .1, 'boards')
        b.box((-.65, .65), (-.65, .65), (1.3, 1.4), 'boards')
    b.at(1.4, 6.5, Z+1.4).lathe([(.52, 0), (.55, .9), (.25, 1.3), (.2, 1.4), (.01, 1.42)], 'rubber', 18)
    b.at()
    with place(b, -1.8, 6, Z, tip=.35):
        b.box((-.9, .9), (-.8, .8), (.3, .36), 'solar')
    __import__('living').washing(b, -2.7, 1.5, 3.0, Z+1.8)
    b.beam((-2.75, 3, Z), (-2.75, 3, Z+1.85), .06, 'galv')
    b.beam((1.55, 3, Z), (1.55, 3, Z+1.85), .06, 'galv')
    shutter(b, -1.4, -.05, 2.3, 2.4, 'galv', .05, .7)
    door(b, 1.7, -.05, 1.3, 2.3, 'iron_black', .06, 1)
    sign(b, '#2f6a48|#f2ead2|CELULARES · BATERÍAS · DRONES', -.6, 2.43, 4.4, .36, -.75)
    for i in range(6):
        b.box((-2.3+i*.33, -2.05+i*.33), (.4, .6), (.5, .5+rng.uniform(.3, .7)), ('blue_plastic', 'petal_b', 'clean')[i % 3])
    meter(b, .55, 1.2)
    return b


def theatre():
    """The old theatre, 12 x 20 m, in cut stone: a low gable on four half columns, green doors, a siren on its tip, torn posters, and a roof that lets in some rain. Today there are wrestling and bingo."""
    b = Build(1211)
    K, B = 'stone_cut', 'red_stone'
    H = 6.6
    holes = ((0, .45, 2.0, 3.1), (-4.1, 1.4, 1.1, 2.1), (4.1, 1.4, 1.1, 2.1))
    wall(b, -6, 6, -.3, H, K, holes, .6, B, 1.4, caps=True)
    door(b, 0, .45, 2.0, 3.1, 'door_green', .35, studs=True, wicket=True)
    for x in (-4.1, 4.1):
        window(b, x, 1.4, 1.1, 2.1, 'door_green', .35, 'panes', 'glass' if x < 0 else 'plywood')
        b.extrude([(x-.95, 3.72), (x+.95, 3.72), (x, 4.25)], -.18, .05, K, axis='y')
        b.box((x-.85, x+.85), (-.16, .05), (3.55, 3.72), K)
        b.box((x-.8, x+.8), (-.16, .05), (1.2, 1.4), K)
    b.extrude([(-1.45, 3.95), (1.45, 3.95), (0, 4.7)], -.25, .05, K, axis='y')
    b.box((-1.35, 1.35), (-.22, .05), (3.75, 3.95), K)
    for x in (-5.5, -2.35, 2.35, 5.5):
        b.at(x, -.05, 0).lathe([(.42, .9), (.36, 1.0), (.36, 1.2), (.33, 5.2), (.44, 5.4), (.46, 5.55)], K, 20)
        b.at().box((x-.48, x+.48), (-.5, .1), (-.3, .9), B)
    b.box((-6.2, 6.2), (-.55, .6), (5.5, 5.75), K)
    b.box((-6.05, 6.05), (-.35, .6), (5.75, 6.5), K)
    b.box((-6.4, 6.4), (-.7, .6), (6.5, 6.8), K)
    b.extrude([(-6.4, 6.8), (6.4, 6.8), (0, 8.9)], -.25, .5, K, axis='y')
    for s in (-1, 1):
        b.beam((s*6.5, -.4, 6.85), (0, -.4, 9.0), .62, K, .24)
    b.board('#a5957f|#4f4438|TEATRO MUNICIPAL', (-4.6, -.365, 5.8), (4.6, -.365, 5.8), (-4.6, -.365, 6.45))
    with place(b, 0, -.28, 7.6, tip=pi/2):
        b.lathe([(.55, 0), (.55, .06), (.45, .08), (.01, .08)], 'clean', 20)
    b.at(0, 0, 9.0).lathe([(.1, 0), (.1, .5), (.3, .55), (.3, .75), (.12, .8), (.34, 1.05), (.01, 1.2)], 'galv', 14)
    b.at()
    for i in range(3):
        b.box((-2.2+.25*i, 2.2-.25*i), (-1.1+.32*i, 0), (-.3, .15*(i+1)), K)
    for x in (-5.5, -2.35, 2.35, 5.5):
        posters(b, x-.35, x+.4, 1.3, 2, -.415)
    b.box((1.25, 2.0), (-.06, 0), (1.3, 2.5), 'old_plank')
    b.board('#b3372c|#f4e3a2|HOY|LUCHA LIBRE|7 PM', (1.25, -.07, 1.3), (2.0, -.07, 1.3), (1.25, -.07, 2.5))
    shell(b, -6, 6, .6, 20, -.3, H-.4, 'old_lime', right=((-4, 3.6, 1.2, 1.4), (3, 3.6, 1.2, 1.4)), left=((-4, 3.6, 1.2, 1.4), (3, 3.6, 1.2, 1.4)), band='mud_wall', high=1.5, skip=('front',))
    for s in (-1, 1):
        with place(b, s*6, 10.3, 0, s*pi/2):
            for u in (-4, 3):
                window(b, u, 3.6, 1.2, 1.4, 'old_plank', .3, pane='plywood' if u*s > 0 else 'glass')
    with place(b, 0, 10.2, 0, pi/2):
        roof(b, -9.7, 9.8, -6, 6, H-.45, 2.2, 'rust_sheet', .4, 'zinc', ends=.1, gables='old_lime', patch=((-5, .3, 2.4, .5, 'blue_sheet'), (2, .1, 1.8, .4, 'zinc')))
    return b


def cable_knot():
    """A pole at the corner with everything that hangs from it: a transformer, coils of old cable, three routers, a lamp, a nest, and cables that reach 9 m to every side."""
    b = Build(1212)
    b.lathe([(.19, -.3), (.1, 9)], 'concrete', 14)
    b.lathe([(.2, .9), (.19, 1.8)], 'band_red', 14)
    for z, w in ((8.6, 1.1), (7.9, .9)):
        b.at().box((-w, w), (-.07, .07), (z-.06, z+.06), 'old_plank')
        for x in np.linspace(-w+.1, w-.1, 4):
            b.at(x, 0, z+.06).lathe([(.03, 0), (.055, .05), (.03, .09), (.05, .14), (.01, .18)], 'hollow', 8)
    b.at(.42, 0, 6.3).lathe([(.27, 0), (.29, .05), (.29, .85), (.2, .95), (.01, .97)], 'galv', 16)
    for x in (-.12, .12):
        b.at(.42+x, 0, 7.2).lathe([(.03, 0), (.05, .06), (.03, .12), (.05, .18), (.01, .26)], 'hollow', 8)
    b.at()
    b.box((-.1, .45), (-.04, .04), (6.5, 6.58), 'galv')
    b.box((-.32, -.1), (-.18, .18), (4.9, 5.5), 'clean')
    b.box((-.3, -.1), (-.12, .1), (5.6, 5.9), 'rubber')
    b.box((.1, .28), (-.12, .12), (5.0, 5.35), 'kiosk_yellow')
    t = np.linspace(0, 4*pi, 41)
    for i, (x, y, z, q) in enumerate(((.0, -.24, 5.6, .3), (-.1, .24, 5.9, .24), (.28, -.1, 4.6, .2))):
        b.pipe([(x+q*cos(a), y+.02*sin(a*2.5), z+q*sin(a)+.02*cos(a*.7)) for a in t], .012, 'rubber', 4)
    b.pipe([(0, -.1, 7.2), (0, -.9, 7.6), (0, -1.5, 7.6)], .03, 'galv', 6)
    b.box((-.14, .14), (-2.0, -1.4), (7.52, 7.62), 'galv')
    b.box((-.11, .11), (-1.95, -1.5), (7.5, 7.525), 'warm')
    leaves(b, [(-.05, .05, 8.05)], 1, .1, .1)
    for i in range(40):
        a = b.rng.uniform(0, 2*pi)
        b.rod((.5+.16*cos(a), .16*sin(a), 7.98), (.5+.2*cos(a+1.3), .2*sin(a+1.3), 8.03+b.rng.uniform(0, .1)), .008, 'old_plank', 3)
    rng = b.rng
    for z, zz, drop, n, s in ((8.75, 8.75, .5, 4, .014), (5.4, 5.6, .8, 7, .012)):  # along the two streets and over the corner
        for i in range(n):
            o = np.linspace(-.9, .9, n)[i] if z > 8 else rng.normal(0, .1)
            for p in ((9, o, zz), (-9, o, zz), (o, 9, zz), (o, -9, zz)):
                f = (o if abs(p[0]) > 1 else 0, 0 if abs(p[0]) > 1 else o, z+(0 if z > 8 else rng.uniform(-.4, .3)))
                e = np.array(p)+(0, 0, 0 if z > 8 else rng.uniform(-.5, .6))
                sagging(b, f if z < 8 else (f[0] if abs(p[1]) > 1 else o, 0, z), e, 'rubber', s, drop*rng.uniform(.6, 1.3))
    for p in ((5, 6, 4.9), (-6, 5, 5.2), (6, -5.5, 5.0), (-5, -6, 4.6), (7, 3, 5.6)):
        sagging(b, (0, 0, 5.3), p, 'rubber', .011, .45)
    for i, (x, tx) in enumerate(((0, '#d8cba8|#3a3a3a|PROFE|DE QUENA'), (0, '#c9b98a|#7a2f4a|COMPRO|BATERÍAS'))):
        b.box((-.15, .15), (-.215-.01*i, -.19), (1.25+i*.42, 1.6+i*.42), 'card')
        b.board(tx, (-.15, -.222-.01*i, 1.25+i*.42), (.15, -.222-.01*i, 1.25+i*.42), (-.15, -.222-.01*i, 1.6+i*.42))
    return b


def bridge():
    """One arch of the Puente Viejo, 12 m along x and 9 m wide: cut stone that floods have stained, a pier with a sharp edge against the water, and a parapet to sit on. Its road is at 0 and its foot at -8."""
    b = Build(1213)
    with place(b, 0, -4.5):
        wall(b, -6, 6, -8, -.1, 'stone_cut', ((0, -8, 9.4, 7.0, 'arch'),), 9.0, 'red_stone', 2.6, back=True)
    for s in (-1, 1):
        b.box((-6, 6), sorted((s*4.1, s*4.62)), (-.35, .9), 'stone_cut')
        b.box((-6, 6), sorted((s*4.04, s*4.7)), (.9, 1.05), 'slab')
        for x in (-6, 6):  # half of a pier at each end
            i = -1 if x > 0 else 1
            b.extrude([(x, s*4.4), (x+i*1.3, s*4.4), (x, s*6.0)], -8, -2.6, 'red_stone', axis='z')
            b.add([((x, s*6.0, -2.6), (x+i*1.3, s*4.4, -2.6), (x, s*4.4, -1.2))[::s*i]], 'stone_cut')
    b.box((-6, 6), (-4.1, 4.1), (-.3, .02), 'cobble')
    b.box((-6, 6), (-3.0, 3.0), (-.2, .05), 'concrete')
    leaves(b, [(x, s*4.72, z) for x, s, z in ((-3, -1, -1.0), (4.6, 1, -2.2), (5.4, -1, -3.4))], 150, .18, .25, .5)
    return b


PIECES = {'old-bridge': bridge, 'town-hall': town_hall, 'town-hall-new': new_hall, 'arcade-stone': arcade_stone, 'arcade-timber': arcade_timber, 'balcony-house': balcony_house, 'mud-house': mud_house, 'three-shops-house': three_shops,
          'corner-shop': corner_shop, 'broken-house': broken_house, 'brick-block': brick_block, 'old-theatre': theatre, 'cable-knot': cable_knot}
COARSE.update({'old-bridge': 2, 'town-hall': 1.0, 'town-hall-new': 1.0, 'cable-knot': .25, 'old-theatre': 1.3, 'brick-block': .9, 'broken-house': 1.2, 'arcade-stone': .9, 'arcade-timber': .8, 'balcony-house': .9, 'corner-shop': .9})
