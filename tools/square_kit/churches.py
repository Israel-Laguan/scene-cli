"""Three old churches, a modern one, and what stands before their doors."""
from math import cos, pi, sin

import numpy as np

from old import (orbs, COARSE, CURB, Build, bell, bucket, clock, cloth_sheet, cross, door, flowers, horn, leaves, place, rail, roof, sagging, shell, sign, sides, slope, solid, stool, umbrella, under_eave, unit, wall, warp,
                 wavy, window, chair)


def solar(b, x, y, z, tip=.3, n=2):
    """Panels that somebody put on an old roof."""
    with place(b, x, y, z, tip=tip):
        for i in range(n):
            b.box((i*1.1, i*1.1+1.04), (0, 1.7), (.1, .14), 'solar')
            b.beam((i*1.1+.2, .1, 0), (i*1.1+.2, .1, .1), .05, 'galv')
            b.beam((i*1.1+.2, 1.6, 0), (i*1.1+.2, 1.6, .1), .05, 'galv')


def stained(b, x, z, w, h, deep=.3):
    """A window of coloured glass in lead."""
    kinds = ('glass_a', 'glass_c', 'glass_b', 'glass_d')
    nx, nz = 3, 6
    for i in range(nx):
        for j in range(nz):
            a, c = x-w/2+w*i/nx, z+h*j/nz
            b.quads([(a, deep, c), (a+w/nx, deep, c), (a+w/nx, deep, c+h/nz), (a, deep, c+h/nz)], kinds[(i*2+j+(j//2)) % 4])
    for i in range(nx+1):
        b.box((x-w/2+w*i/nx-.012, x-w/2+w*i/nx+.012), (deep-.02, deep), (z, z+h), 'iron_black')
    for j in range(nz+1):
        b.box((x-w/2, x+w/2), (deep-.02, deep), (z+h*j/nz-.012, z+h*j/nz+.012), 'iron_black')


def gable(b, half, z, rise, kind, y=0., deep=.5, hole=None, steps=12):
    """The top of a front wall with soft shoulders."""
    xs = np.linspace(-half, half, steps+1)
    f = lambda x: z+rise*(1-(abs(x)/half)**1.35)
    for a, c in zip(xs, xs[1:]):
        b.quads([(a, y, z), (c, y, z), (c, y, f(c)), (a, y, f(a))], kind)
        b.quads([(c, y+deep, z), (a, y+deep, z), (a, y+deep, f(a)), (c, y+deep, f(c))], kind)
        b.quads([(a, y, f(a)), (c, y, f(c)), (c, y+deep, f(c)), (a, y+deep, f(a))], kind, shade=1.05)


def adobe():
    """The church of a fishing village, 9 x 25 m: thick leaning mud walls with lime that runs off, a small bell tower, a roof of old tiles, and narrow windows of coloured glass."""
    b = Build(1001)
    K, B = 'old_lime', 'mud_wall'
    hi = 5.4
    shell(b, -4.5, 4.5, 0, 25, -.4, hi, K, front=((0, 0, 2.1, 3.3, 'arch'), (0, 4.1, .8, 1.1)), right=((-7, 2.2, .7, 1.7, 'arch'), (-1, 2.2, .7, 1.7, 'arch'), (5, 2.2, .7, 1.7, 'arch')), left=((7, 2.2, .7, 1.7, 'arch'), (1, 2.2, .7, 1.7, 'arch'), (-5, 2.2, .7, 1.7, 'arch')), band=B, high=1.15, deep=.9)
    for name, (x, y, _, turn), half in sides(b, -4.5, 4.5, 0, 25):
        if name in ('left', 'right'):
            with place(b, x, y, 0, turn):
                for u in ((-7, -1, 5) if name == 'right' else (7, 1, -5)):
                    stained(b, u, 2.2, .7, 1.7, .5)
                for u in ((-10, -4, 2, 8) if name == 'right' else (10, 4, -2, -8)):  # buttresses
                    b.extrude([(0, -.4), (-1.1, -.4), (-.75, 2.2), (-.3, 3.6), (0, 3.8)], u-.55, u+.55, K)
                    b.extrude([(0, -.4), (-1.16, -.4), (-1.0, .9), (0, .9)], u-.58, u+.58, B)
    gable(b, 4.5, hi, 2.9, K, deep=.9)
    for x, y in ((4.5, 0), (4.5, 25), (-4.5, 25)):  # soft corners
        b.pipe([(x*.95, y+(.25 if y == 0 else -.25), -.4), (x*.95, y+(.25 if y == 0 else -.25), hi)], .42, K, 14)
    door(b, 0, 0, 2.1, 3.3, 'door_green', .55, ajar=.9, studs=True, wicket=True)
    b.beam((-1.35, .02, 3.42), (1.35, .02, 3.42), .2, 'old_plank', .22)
    window(b, 0, 4.1, .8, 1.1, 'old_plank', .4, 'grille')
    with place(b, 0, 13, 0, pi/2):
        roof(b, -12.0, 12.2, -4.5, 4.5, hi-.05, 2.6, 'tile_roof', .6, ends=.2, patch=((-3, .3, 2.2, .3, 'zinc'), (5, .55, 1.6, .28, 'rust_sheet')), gables=K)
    cross(b, 0, .45, hi+2.85, 1.3, 'old_plank', .11)
    # The bell tower on the left.
    T = (-7.7, -4.3, -.2, 3.2)
    shell(b, *T, -.4, 6.2, K, front=((0, 1.0, .7, 1.5),), band=B, high=1.2, deep=.6)
    with place(b, -6, -.2):
        window(b, 0, 1.0, .7, 1.5, 'old_plank', .3, 'grille')
    b.box((-7.9, -4.1), (-.4, 3.4), (6.1, 6.45), K)
    U = (-7.35, -4.65, .15, 2.85)
    arch = ((0, 6.85, 1.15, 1.75, 'arch'),)
    shell(b, *U, 6.45, 9.0, K, arch, arch, arch, arch, deep=.5, back=True)
    b.box((-7.3, -4.7), (.2, 2.8), (6.4, 6.5), B)
    b.box((-7.55, -4.45), (-.05, 3.05), (9.0, 9.25), K)
    for i in range(3):
        d = .35+i*.38
        b.box((-7.35+d, -4.65-d), (.15+d, 2.85-d), (9.25+i*.4, 9.7+i*.4), K)
    cross(b, -6, 1.5, 10.4, 1.1, 'iron_black')
    bell(b, -6, 1.5, 8.45, .4, 1.2)
    horn(b, -5.1, .1, 8.9, -.2)
    for x in (-7.3, -4.7):
        b.box((x-.16, x+.16), (-.2, .1), (9.3, 9.5), 'galv')
    b.rod((-4.6, 2.9, 9.2), (-4.6, 2.9, 11.3), .02, 'galv', 5)
    for z in (10.5, 10.8, 11.1):
        b.beam((-5.0, 2.9, z), (-4.2, 2.9, z), .02, 'galv')
    b.pipe([(-4.35, -.25, 8.9), (-4.33, -.24, 6.6), (-4.2, -.26, 3.0), (-4.1, -.2, 2.4), (-2.6, -.03, 2.5)], .014, 'rubber', 4)
    b.box((3.0, 3.9), (-.05, 0), (1.3, 1.95), 'old_plank')
    b.board('#d9d2c0|#39404a|MISA 7 AM|DOMINGO 10 AM', (3.0, -.06, 1.3), (3.9, -.06, 1.3), (3.0, -.06, 1.95))
    for x in (-3.3, 3.4):
        b.box((x-.6, x+.6), (-.75, -.1), (-.3, .42), K)
    b.rocks([(x, b.rng.normal(-.3, .12), 0, b.rng.uniform(.06, .2)) for x in b.rng.uniform(-4, 4, 18)], 'slope')
    warp(b, lambda p: np.stack([np.where(p[:, 0] > -4, p[:, 0]*(1-.012*np.clip(p[:, 2], 0, 9)), -6+(p[:, 0]+6)*(1-.02*np.clip(p[:, 2], 0, 9))), p[:, 1]+.018*np.clip(p[:, 2], 0, 9)*(p[:, 1] < 4), p[:, 2]], 1))
    return b


def two_towers():
    """The church of Vieja Las Flores, 19 x 32 m: yellow with white edges and an oxblood base, two towers that are not equal, blue domes, clocks that do not agree, and cables."""
    b = Build(1002)
    K, B, W = 'ochre', 'band_red', 'lime'
    hi = 10.2
    wall_holes = ((0, .5, 2.6, 4.3, 'arch'), (-3.2, .5, 1.5, 3.1, 'arch'), (3.2, .5, 1.5, 3.1, 'arch'), (0, 6.3, 1.7, 2.3, 'arch'), (-3.2, 6.3, 1.0, 1.9, 'arch'), (3.2, 6.3, 1.0, 1.9, 'arch'))
    wall(b, -4.8, 4.8, -.3, hi, K, wall_holes, .8, B, 2.0, trim=W)
    door(b, 0, .5, 2.6, 4.3, 'door_brown', .5, ajar=.8, studs=True, wicket=True)
    for x in (-3.2, 3.2):
        door(b, x, .5, 1.5, 3.1, 'door_brown', .5, studs=True)
        window(b, x, 6.3, 1.0, 1.9, 'old_plank', .4)
    stained(b, 0, 6.3, 1.7, 2.3, .45)
    gable(b, 3.9, hi, 2.9, K, deep=.8)
    for y0, y1, z0, z1, x in ((-.35, .9, hi-.05, hi+.35, 4.8), (-.25, .1, 5.3, 5.6, 4.8)):
        b.box((-x, x), (y0, y1), (z0, z1), W)
    b.box((-.9, .9), (-.05, .85), (hi+2.6, hi+3.1), W)
    cross(b, 0, .4, hi+3.0, 1.9, 'iron_black', .1)
    with place(b, 0, 0, hi+1.35, tip=pi/2):
        b.lathe([(.75, -.02), (.75, .1), (.55, .1)], W, 24)
        b.lathe([(.56, .03), (.01, .03)], 'glass_a', 24)
    b.box((-4.9, 4.9), (-1.2, .1), (-.3, .18), 'stone_cut')
    b.box((-4.9, 4.9), (-.8, .1), (.18, .5), 'stone_cut')
    for s, top in ((-1, 0.), (1, -.9)):
        x0, x1 = sorted((s*4.8, s*9.5))
        T = (x0, x1, -.5, 4.2)
        f = ((0, 1.9, .9, 1.9, 'arch'), (0, 6.6, .9, 1.7, 'arch'))
        shell(b, *T, -.3, 10.2+top, K, f, f if s > 0 else (), (), f if s < 0 else (), band=B, high=2.0, deep=.6, trim=W)
        with place(b, s*7.15, -.5):
            for z in (1.9, 6.6):
                window(b, 0, z, .9, 1.8, 'old_plank', .3, 'grille')
        for x in (x0, x1):
            for y in (-.5, 4.2):
                b.box((x-.28, x+.28), (y-.28, y+.28), (1.7, 10.2+top), W)
                b.box((x-.34, x+.34), (y-.34, y+.34), (-.3, 1.7), B)
        z = 10.2+top
        for a, c, o in ((z, z+.35, .45), (5.3, 5.6, .32)):
            b.box((x0-o, x1+o), (-.5-o, 4.2+o), (a, c), W)
        U = (x0+.45, x1-.45, -.05, 3.75)
        arch = ((0, z+1.0, 1.55, 2.7, 'arch'),)
        shell(b, *U, z+.35, z+4.3, K, arch, arch, arch, arch, deep=.55, back=True)
        for q in (0, pi/2, pi, -pi/2):
            with place(b, s*7.15, 1.85, 0, q):
                b.box((-.95, .95), (-1.93, -1.83), (z+.95, z+1.05), W)
                rail(b, [(-.78, -1.8, z+1.0), (.78, -1.8, z+1.0)], 'iron_black', .8, .4)
        for x in (U[0], U[1]):
            for y in (U[2], U[3]):
                b.box((x-.2, x+.2), (y-.2, y+.2), (z+.35, z+4.3), W)
        b.box((U[0], U[1]), (U[2], U[3]), (z+.3, z+.5), 'band_grey')
        b.box((U[0]-.4, U[1]+.4), (U[2]-.4, U[3]+.4), (z+4.3, z+4.65), W)
        bell(b, s*7.15, 1.85, z+3.25, .55 if s < 0 else .42, 1.6)
        with place(b, s*7.15, 1.85, z+4.65):
            b.lathe([(1.75, 0), (1.75, .55)], K, 24)
            b.lathe([(1.9, .55), (1.9, .7), (1.7, .7)], W, 24)
            b.lathe([(1.72, .7), (1.68, 1.1), (1.45, 1.7), (.95, 2.25), (.35, 2.5)], 'band_blue', 24)
            b.lathe([(.35, 2.45), (.35, 3.1), (.45, 3.1), (.1, 3.5)], W, 12)
        cross(b, s*7.15, 1.85, z+8.05, 1.1, 'iron_black')
        with place(b, s*7.15, -.5):
            clock(b, 0, 9.0+top*.9, .62, 3.35 if s < 0 else 10.8)
        for q in (x0+.3, x1-.3):
            b.box((q-.16, q+.16), (-1.0, -.7), (z+.35, z+.62), 'galv')
            b.box((q-.13, q+.13), (-1.02, -1.0), (z+.38, z+.58), 'warm')
    horn(b, -6.1, -.35, 14.9, -.3)
    horn(b, -8.3, -.35, 14.9, .3)
    # Behind: the nave with a tin roof.
    nave = tuple((u, 4.2, 1.1, 2.4, 'arch') for u in (-9, -3, 3, 9))
    shell(b, -7.2, 7.2, 4.2, 32, -.3, 8.6, 'rose', right=nave, left=nave, band=B, high=1.6, deep=.6, skip=('front',))
    for s in (-1, 1):
        with place(b, s*7.2, 18.1, 0, s*pi/2):
            for u in (-9, -3, 3, 9):
                window(b, u, 4.2, 1.1, 2.4, 'old_plank', .35)
            for u in (-12, -6, 0, 6, 12):
                b.extrude([(0, -.3), (-.9, -.3), (-.6, 5.4), (0, 6.2)], u-.4, u+.4, 'rose')
    with place(b, 0, 18.3, 0, pi/2):
        roof(b, -17.2, 13.8, -7.2, 7.2, 8.55, 3.0, 'zinc', .5, ends=.15, gables='rose', patch=((-8, .2, 2.4, .4, 'rust_sheet'), (3, .5, 1.8, .4, 'blue_sheet')))
    sign(b, '#d9d2c0|#5a2a22|PARROQUIA SANTA ROSA DEL RÍO', 0, 5.75, 4.4, .42, -.12)
    b.pipe([(-5.2, -.55, 14.6), (-5.1, -.9, 10.5), (-5.0, -.85, 5.2), (-4.6, -.06, 5.0), (-2, -.06, 5.1)], .016, 'rubber', 4)
    b.rod((8.6, 3.2, 13.9), (8.6, 3.2, 17.5), .03, 'galv', 5)
    return b


def tin():
    """Iglesia Vieja, 12 x 27 m: the church that the builders of the new city made for themselves from what the site had. Timber, fence sheets in three colours, a stepped tower over the porch, and a door from a container."""
    b = Build(1003)
    hi = 5.6
    rng = b.rng
    kinds = ('site_teal', 'site_teal', 'site_white', 'site_teal', 'site_yellow')
    b.box((-6.1, 6.1), (-3.2, 24.1), (-.4, .45), 'boards')
    for name, (x, y, _, turn), half in sides(b, -6, 6, 0, 24):
        with place(b, x, y, 0, turn):
            if name in ('left', 'right'):
                wins = (-8.4, -3.6, 1.2, 6.0)
                for i, u in enumerate(np.arange(-12, 12, 1.2)):
                    hole = tuple((w, 2.0, 1.0, 2.0, 'arch') for w in wins if u-.01 <= w-.5 and w+.5 <= u+1.21)
                    wall(b, u, u+1.2, .45, hi, kinds[rng.integers(5)], hole, .14, top=False)
                for w in wins:
                    window(b, w, 2.0, 1.0, 2.0, 'clean', .1, pane='glass')
                for u in np.arange(-12, 12.1, 2.4):
                    b.box((u-.07, u+.07), (-.08, .05), (.4, hi), 'old_plank')
                b.box((-12, 12), (-.09, .02), (.42, .62), 'old_plank')
            elif name == 'front':
                wall(b, -6, 6, .45, hi, 'site_teal', ((0, .45, 2.2, 3.2), (-3.8, 1.9, 1.0, 1.9, 'arch'), (3.8, 1.9, 1.0, 1.9, 'arch')), .14, top=False)
                for w in (-3.8, 3.8):
                    window(b, w, 1.9, 1.0, 1.9, 'clean', .1)
                door(b, 0, .45, 2.2, 3.2, 'box_orange' if 'box_orange' in solid.MATERIALS else 'site_yellow', .08, ajar=1.1)
            else:
                wall(b, -6, 6, .45, hi, 'site_white', (), .14, top=False)
    rise = 3.4
    for s, y in ((-1, 0), (1, 24)):
        t = [(-6, y, hi), (6, y, hi), (0, y, hi+rise)]
        b.add([t if s < 0 else t[::-1]], 'site_teal' if s < 0 else 'site_white')
    with place(b, 0, 12, 0, pi/2):
        roof(b, -12, 12, -6, 6, hi, rise, 'rust_sheet', .5, 'zinc', ends=.3, patch=((-9, .15, 2.4, .5, 'zinc'), (2, .3, 3.6, .55, 'blue_sheet')))
        b.rocks([(x, -3.2, hi+rise*.47+.1, .3) for x in (-10, -6, -1, 5, 9)], 'rock')
    for s in (-1, 1):
        b.beam((s*6.6, -.3, hi-.3), (0, -.3, hi+rise+.05), .1, 'clean', .3)
    # The porch: round arches of planks on posts.
    xs = (-5.4, -1.8, 1.8, 5.4)
    for x in xs:
        b.beam((x, -2.9, .45), (x, -2.9, 3.6), .22, 'old_plank')
        b.box((x-.2, x+.2), (-3.1, -2.7), (.4, .7), 'concrete')
    with place(b, 0, -3.0):
        for a, c in zip(xs, xs[1:]):
            wall(b, a, c, 2.3, 4.15, 'old_plank', (((a+c)/2, 2.3, c-a-.24, 1.5, 'arch'),), .12, back=True)
    for s in (-1, 1):
        with place(b, s*5.4, -1.5, 0, s*pi/2):
            wall(b, -1.5, 1.5, 2.3, 4.15, 'old_plank', ((0, 2.3, 2.5, 1.4, 'arch'),), .12, back=True)
    slope(b, -5.9, 5.9, -3.4, 4.05, 0, 4.95, 'blue_sheet', .04)
    for i in range(3):
        b.box((-2.2, 2.2), (-3.2-.34*(i+1), -3.2-.34*i), (-.4, .45-.15*(i+1)), 'old_plank')
    # The tower in three steps.
    z = hi+rise-2.2
    for i, (w, h, k) in enumerate(((3.4, 3.6, 'site_teal'), (2.6, 2.6, 'site_yellow'), (1.8, 2.0, 'site_white'))):
        arch = ((0, z+h*.42, w*.38, h*.42, 'arch'),) if i else ((0, z+1.5, .9, 1.4, 'arch'),)
        shell(b, -w/2, w/2, 1.9-w/2, 1.9+w/2, z, z+h, k, arch, arch, arch, arch, deep=.12, back=i > 0)
        for x in (-w/2, w/2):
            for y in (1.9-w/2, 1.9+w/2):
                b.beam((x, y, z), (x, y, z+h), .16, 'clean')
        if not i:
            for q in (0, pi/2, -pi/2, pi):
                with place(b, 0, 1.9, 0, q):
                    with place(b, 0, -w/2):
                        window(b, 0, z+1.5, .9, 1.4, 'clean', .08)
        z += h
        o = w/2+.28
        q = [(-o, 1.9-o), (o, 1.9-o), (o, 1.9+o), (-o, 1.9+o)]
        n = (2.6/2 if i == 0 else .9 if i == 1 else .05)
        r = [(-n, 1.9-n), (n, 1.9-n), (n, 1.9+n), (-n, 1.9+n)]
        up = .5 if i < 2 else 2.0
        for j in range(4):
            k2 = (j+1) % 4
            b.quads([(*q[j], z-.05), (*q[k2], z-.05), (*r[k2], z+up), (*r[j], z+up)], 'rust_sheet' if i < 2 else 'zinc')
        b.quads([(*p, z-.06) for p in q[::-1]], 'old_plank', shade=.6)
        z += .12
    cross(b, 0, 1.9, z+1.8, 1.5, 'galv', .08)
    bell(b, 0, 1.9, z-.75, .34, .7)
    horn(b, .9, .55, z-2.4, .3)
    sign(b, '#cfa444|#2a2622|IGLESIA DE LOS CONSTRUCTORES|LEVANTADA EN 2034', 0, 4.45, 3.4, .62, -3.2)
    for s in (-1, 1):
        with place(b, s*3.6, -3.05, 3.2):
            b.lathe([(.1, 0), (.13, .2), (.02, .3)], 'warm', 8)
    for x in (-4.4, 4.4):
        b.at(x, -2.2, .45).lathe([(.25, 0), (.3, .42), (.27, .42), (.01, .36)], 'yellow', 12)
        b.at()
        flowers(b, x, -2.2, .95, .3, 40)
    b.pipe([(6.1, -.2, 5.0), (6.3, -1.2, 4.9), (6.3, -1.4, .5)], .04, 'galv', 6)
    return b


def parish():
    """A parish of the later town, 15 x 24 m: brick panels in a frame of concrete, a tall plain tower that stands apart, and steel bars left open for a floor that never came."""
    b = Build(1004)
    hi = 7.2
    H, C = 'hollow', 'boards'
    for x in (-7.5, -3.75, 3.75, 7.5):
        b.box((x-.2, x+.2), (-.2, .25), (-.4, hi+(1.9 if abs(x) < 4 else 0)), C)
    wall(b, -7.5, -3.75, -.3, hi, H, ((-5.6, 1.4, .5, 4.0), ), .25)
    wall(b, 3.75, 7.5, -.3, hi, H, ((5.6, 1.4, .5, 4.0),), .25)
    wall(b, -3.75, 3.75, -.3, hi+1.6, 'render_white', ((0, .3, 3.2, 4.6, 'arch'),), .6, 'band_red', 1.3, trim='clay_red')
    for x in (-5.6, 5.6):
        for k in range(5):
            b.box((x-.25, x+.25), (.1, .14), (1.4+k*.8, 1.4+k*.8+.76), ('glass_a', 'glass_c', 'glass_b', 'glass_d', 'glass_a')[k])
    door(b, 0, .3, 3.2, 3.1, 'door_red', .4, ajar=.7)
    b.box((-1.6, 1.6), (.4, .5), (3.4, 5.0), 'glass')
    b.box((-1.7, 1.7), (.2, .5), (3.35, 3.5), C)
    cross(b, 0, -.06, 5.5, 2.4, 'iron_black', .16)
    b.box((-7.7, 7.7), (-.25, .35), (hi-.25, hi+.1), C)
    b.box((-3.95, 3.95), (-.35, .7), (hi+1.5, hi+1.85), C)
    for s in (-1, 1):
        with place(b, s*7.5, 12, 0, s*pi/2):
            for u in np.arange(-12, 12, 4):
                wall(b, u, u+4, -.3, hi, H, ((u+2, 4.2, 2.6, 1.5),), .25)
                window(b, u+2, 4.2, 2.6, 1.5, 'clean', .1)
                b.box((u-.18, u+.18), (-.12, .2), (-.4, hi+.1), C)
            b.box((11.85, 12.2), (-.12, .2), (-.4, hi+.1), C)
            b.box((-12, 12), (-.1, .2), (hi-.2, hi+.1), C)
    with place(b, 0, 24, 0, pi):
        wall(b, -7.5, 7.5, -.3, hi, H, (), .25)
    with place(b, 0, 12.3, 0, pi/2):
        roof(b, -11.6, 11.9, -7.5, 7.5, hi+.05, 2.6, 'rust_sheet', .7, ends=.2, gables=H, patch=((-4, .1, 3, .6, 'zinc'),))
    # The tower.
    X, Y = 10.6, 1.6
    for z in np.arange(0, 15, 3.):
        for q in (0, pi/2, pi, -pi/2):
            with place(b, X, Y, 0, q):
                with place(b, 0, -1.6):
                    top = z == 12
                    wall(b, -1.6, 1.6, z-(.3 if z == 0 else 0), z+3, H, ((0, z+.5, 1.5, 2.1, 'arch'),) if top else ((0, z+.9, .3, 1.5),) if z else (), .25, back=top)
                    b.box((-1.72, 1.72), (-.08, .3), (z+2.8, z+3.05), C)
    for x in (-1.6, 1.6):
        for y in (-1.6, 1.6):
            b.box((X+x-.17, X+x+.17), (Y+y-.17, Y+y+.17), (-.4, 15.05), C)
            for i in (-.08, .08):
                b.rod((X+x+i, Y+y-i, 15), (X+x+i*1.5, Y+y-i, 15.9+b.rng.uniform(0, .4)), .014, 'iron', 4)
    b.box((X-1.9, X+1.9), (Y-1.9, Y+1.9), (15, 15.2), C)
    for a in range(4):
        q = [(X-1.5, Y-1.5), (X+1.5, Y-1.5), (X+1.5, Y+1.5), (X-1.5, Y+1.5)]
        b.add([((*q[a], 15.2), (*q[(a+1) % 4], 15.2), (X, Y, 16.9))], 'rust_sheet')
    cross(b, X, Y, 16.8, 1.6, 'galv', .1)
    bell(b, X, Y, 14.3, .42, 1.5)
    with place(b, X, Y-1.6):
        clock(b, 0, 10.9, .7, 7.2, -.1)
        b.board('#9a5f48|#c9b9a2|SAN|ISIDRO', (-1.2, -.02, 6.8), (1.2, -.02, 6.8), (-1.2, -.02, 8.2))
    horn(b, X+1.3, Y-1.9, 12.4, .3)
    b.box((-4.2, 4.2), (-1.6, -.1), (-.3, .15), 'chess_red')
    b.box((-3.6, 3.6), (-.9, -.1), (.15, .3), 'chess_red')
    return b


def atrium_wall():
    """6 m of the low wall of a churchyard, mud brick under lime, with a stepped top. Join them along x."""
    b, n = Build(1005), wavy(61)
    xs = np.linspace(-3, 3, 19)
    top = lambda x: 1.35+.1*(n(x/6, .3)-.5)
    for a, c in zip(xs, xs[1:]):
        for z0, z1, d, k in ((-.3, .55, .36, 'mud_wall'), (.55, None, .3, 'old_lime')):
            h = [z1 or top(a), z1 or top(c)]
            for s in (-1, 1):
                q = [(a, s*d, z0), (c, s*d, z0), (c, s*(d-.02), h[1]), (a, s*(d-.02), h[0])]
                b.quads(q if s < 0 else q[::-1], k)
        b.quads([(a, -.28, top(a)), (c, -.28, top(c)), (c, 0, top(c)+.14), (a, 0, top(a)+.14)], 'old_lime')
        b.quads([(a, 0, top(a)+.14), (c, 0, top(c)+.14), (c, .28, top(c)), (a, .28, top(a))], 'old_lime')
        b.quads([(a, -.36, .55), (c, -.36, .55), (c, -.28, .56), (a, -.28, .56)], 'mud_wall')
        b.quads([(a, .28, .56), (c, .28, .56), (c, .36, .55), (a, .36, .55)], 'mud_wall')
    for x in (-2.25, -.75, .75, 2.25):
        b.box((x-.28, x+.28), (-.27, .27), (1.3, 1.72), 'old_lime')
        b.box((x-.15, x+.15), (-.2, .2), (1.72, 1.92), 'old_lime')
    b.rocks([(b.rng.uniform(-2.8, 2.8), b.rng.choice((-1, 1))*b.rng.uniform(.4, .8), 0, b.rng.uniform(.06, .22)) for _ in range(16)], 'slope')
    leaves(b, [(-1.6, -.45, .1), (1.9, .5, .1), (2.4, -.45, .1)], 130, .16, .14)
    return b


def atrium_gate():
    """The gate in that wall, 3.6 m wide: an arch with steps on its shoulders, a cross, and paper flowers from the last fiesta."""
    b = Build(1006)
    K = 'old_lime'
    wall(b, -1.8, 1.8, -.3, 3.3, K, ((0, -.3, 2.0, 3.2, 'arch'),), .8, 'mud_wall', .9, back=True)
    for s in (-1, 1):
        q = [(s*1.8, 0, -.3), (s*1.8, .8, -.3), (s*1.8, .8, 3.3), (s*1.8, 0, 3.3)]
        b.quads(q if s > 0 else q[::-1], K)
        b.box(sorted((s*1.35, s*2.05)), (-.14, .94), (-.3, .7), 'mud_wall')
    for i, w in enumerate((1.45, 1.05, .65, .32)):
        b.box((-w, w), (.05+.05*i, .75-.05*i), (3.3+.32*i, 3.64+.32*i), K)
    cross(b, 0, .4, 4.55, 1.0, 'old_plank', .1)
    ang = np.linspace(0, pi, 15)
    spots = [(1.06*cos(a), -.05, 1.9+1.06*sin(a)) for a in ang]
    leaves(b, spots, 420, .22, .1)
    for i, p in enumerate(spots):
        flowers(b, p[0], p[1]-.06, p[2], .1, 8, .05, (('petal_a', 'petal_b', 'petal_c', 'petal_d')[i % 4],))
    for i in range(9):
        x = -.85+i*.21
        b.quads([(x, .3, 2.25), (x+.16, .3, 2.25), (x+.16, .3, 2.55), (x, .3, 2.55)], ('petal_a', 'petal_b', 'blue_plastic', 'petal_c')[i % 4])
        b.quads([(x+.16, .305, 2.25), (x, .305, 2.25), (x, .305, 2.55), (x+.16, .305, 2.55)], ('petal_a', 'petal_b', 'blue_plastic', 'petal_c')[i % 4])
    sagging(b, (-.98, .3, 2.56), (.98, .3, 2.56), drop=0)
    with place(b, -1.0, .75, -.1, turn=1.25):
        b.box((0, .95), (-.03, .03), (0, 2.0), 'door_green')
    b.box((1.1, 1.62), (-.06, 0), (1.3, 1.75), 'old_plank')
    b.board('#cfc6b2|#3a3a3a|NO AMARRAR|ANIMALES', (1.1, -.07, 1.3), (1.62, -.07, 1.3), (1.1, -.07, 1.75))
    return b


def steps():
    """The steps before a church, 9 m wide and 1.2 m high, worn in the middle, where people sell flowers and candles."""
    b, n = Build(1007), wavy(62)
    xs = np.linspace(-4.5, 4.5, 31)
    worn = lambda x: .05*np.exp(-(x/1.7)**2)+.018*(n(x/5, .2)-.5)
    count, h, d = 8, .15, .36
    for i in range(count):
        y0, z0 = -count*d+i*d, i*h
        for a, c in zip(xs, xs[1:]):
            za, zc = z0+h-worn(a), z0+h-worn(c)
            b.quads([(a, y0, z0-.07), (c, y0, z0-.07), (c, y0, zc), (a, y0, za)], 'stone_cut', shade=.9)
            e = y0+d+.01
            b.quads([(a, y0, za), (c, y0, zc), (c, e, zc-.0), (a, e, za-.0)], 'stone_cut')
    b.box((-4.5, 4.5), (0, 1.5), (-.3, count*h), 'slab')
    for s in (-1, 1):
        b.extrude([(-count*d, -.3), (0, -.3), (0, count*h), (-count*d, .1)], s*4.5-.02, s*4.5+.02, 'stone_cut')
        b.box(sorted((s*4.5, s*5.1)), (-count*d-.3, 1.5), (-.3, .5), 'stone_cut')
        b.box(sorted((s*4.5, s*5.1)), (-1.2, 1.5), (.5, count*h+.25), 'stone_cut')
    at = lambda i: (-count*d+(i+.5)*d, (i+1)*h)
    for x, i, k in ((-3.9, 1, 'blue_plastic'), (-3.5, 1, 'white_plastic'), (-3.1, 1, 'green_steel'), (-3.7, 2, 'red_plastic'), (-3.2, 2, 'blue_plastic'), (3.0, 1, 'white_plastic'), (3.45, 1, 'blue_plastic'), (3.9, 2, 'red_plastic'), (3.3, 2, 'blue_plastic')):
        y, z = at(i)
        bucket(b, x, y, z, k, .14, .32)
        flowers(b, x, y, z+.5, .2, 60, .045, (('petal_a', 'petal_c'), ('petal_b', 'petal_c'), ('petal_d', 'petal_a'))[int(x*10) % 3])
    for i in range(34):  # candles in the worn middle
        x, k = b.rng.normal(-1.0, .5), 5+i % 3
        y, z = at(k)
        r = b.rng.uniform(.1, .24)
        with place(b, x, y+b.rng.uniform(-.1, .1), z-.05):
            b.lathe([(.022, 0), (.02, r), (.003, r)], ('petal_c', 'petal_b', 'red_plastic')[i % 3], 6)
            b.lathe([(.008, r+.01), (.012, r+.03), (.002, r+.07)], 'candle', 5)
    p = np.stack([b.rng.normal(.3, 1.6, 130), b.rng.uniform(-count*d, -.1, 130)], 1)
    k = np.clip(((p[:, 1]+count*d)/d).astype(int), 0, count-1)
    for j, kind in enumerate(('petal_a', 'petal_b', 'petal_c')):
        m = np.arange(len(p)) % 3 == j
        orbs(b, np.c_[p[m], (k[m]+1)*h-.02], .022, kind, .3)
    y, z = at(0)
    b.box((1.6, 2.5), (-3.6, -3.05), (0, .5), 'crate')
    for i in range(6):
        with place(b, 1.72+i*.14, -3.3, .5):
            b.lathe([(.035, 0), (.035, .3), (.004, .31)], ('petal_c', 'petal_a', 'petal_b')[i % 3], 8)
    umbrella(b, 2.9, -3.6, 0, .95, 2.0, ('tarp', 'petal_b'))
    stool(b, 2.9, -3.2, 0)
    return b


def calvary():
    """A stone cross on three round steps, with a cloth and fresh flowers."""
    b = Build(1008)
    for i, r in enumerate((1.5, 1.1, .72)):
        b.at(0, 0, i*.26).lathe([(r, -.2), (r, .24), (r-.03, .26), (.01, .26)], 'red_stone', 8)
    b.at(0, 0, .78).lathe([(.42, 0), (.36, .55), (.4, .6), (.4, .68), (.01, .68)], 'red_stone', 8)
    b.at()
    b.extrude([(-.15, 1.4), (.15, 1.4), (.11, 3.5), (-.11, 3.5)], -.13, .13, 'red_stone')
    b.extrude([(-.15, 1.4), (.15, 1.4), (.11, 3.5), (-.11, 3.5)], -.1, .1, 'red_stone', axis='y')
    b.box((-.62, .62), (-.12, .12), (2.72, 2.98), 'red_stone')
    for s in (-1, 1):
        xs = np.linspace(s*.5, 0, 6)
        for a, c in zip(xs, xs[1:]):
            f = lambda x: 3.02-.55*(1-(abs(x)/.5))
            q = [(a, -.16, f(a)-.16), (c, -.17, f(c)-.16), (c, -.17, f(c)), (a, -.16, f(a))]
            b.quads(q if s < 0 else q[::-1], 'petal_c')
            b.quads([(x, y+.012, z) for x, y, z in (q[::-1] if s < 0 else q)], 'petal_c')
        w = [(s*.5-.07, -.17, 2.0), (s*.5+.07, -.17, 2.05), (s*.5+.07, -.17, 3.02), (s*.5-.07, -.17, 3.02)]
        b.quads(w, 'petal_c')
        b.quads([(x, y+.012, z) for x, y, z in w[::-1]], 'petal_c')
    for a in np.linspace(3.6, 5.9, 5):
        x, y = .95*cos(a), .95*sin(a)
        bucket(b, x, y, .52, ('blue_plastic', 'red_plastic', 'white_plastic')[int(a*3) % 3], .09, .2)
        flowers(b, x, y, .84, .14, 36, .04)
    return b


PIECES = {'church-adobe': adobe, 'church-two-towers': two_towers, 'church-tin': tin, 'parish-brick': parish, 'atrium-wall': atrium_wall, 'atrium-gate': atrium_gate, 'church-steps': steps, 'chapel-cross': calvary}
COARSE.update({'church-adobe': 1.5, 'church-two-towers': 1.5, 'church-tin': 1.3, 'parish-brick': 1.4, 'chapel-cross': .8})
