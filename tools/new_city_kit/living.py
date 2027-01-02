"""Homes: plain new flats, a half house that its family completes, a front that shouts, and a camp under the metro."""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, M, Build, painted, plain, rail, rgb, solid, wavy, window_on
import public  # noqa: F401  for its materials

F = 3.0  # a floor, as in the old kit

solid.MATERIALS.update(
    cream=(painted(600, '#c9bda4', .93, .2, '#9a8f7c'), 4, .93, 0), peach=(painted(601, '#cf9a7a', .92, .18, '#a08672'), 3.5, .93, 0), sky_paint=(painted(602, '#7d9cb4', .92, .18, '#948b7e'), 3.5, .93, 0),
    lime_paint=(painted(603, '#a4ad72', .92, .18, '#948b7e'), 3.5, .93, 0), hollow=(solid.masonry(604, '#9a5f48', '#b9795a', 10, 5, False), 2, .95, 0), block=(solid.masonry(605, '#8f8a82', '#aaa59b', 10, 5, False), 2, .95, 0),
    show_orange=(painted(606, '#d06f2c', .988, .08), 4, .6, 0), show_green=(painted(607, '#2f8a5f', .988, .08), 4, .6, 0), show_violet=(painted(608, '#70408a', .988, .08), 4, .6, 0), show_gold=(painted(609, '#d4a83a', .988, .08), 4, .5, .2),
    cloth_a=(plain(620, '#d6d3ca', .12), 1, .98, 0), cloth_b=(plain(621, '#6d8fae', .2), 1, .98, 0), cloth_c=(plain(622, '#a23f3c', .2), 1, .98, 0), cloth_d=(plain(623, '#cfa84a', .2), 1, .98, 0), cloth_e=(plain(624, '#4f7f6c', .2), 1, .98, 0),
    tarp=(plain(610, '#2f6fa3', .25, .4), 2, .7, 0), card=(plain(611, '#a5845a', .25, .2), 1.5, .95, 0), blanket=(plain(612, '#7a3f4a', .3, .4), 1, .98, 0), fire=(plain(613, '#ffb060', 0), 1, .5, 0), show_glass=(plain(614, '#31586a', .2), 2, .08, .7))
solid.GLOW.update(fire=(5, 2.2, .7))


def washing(b, x0, x1, y, z):
    """A line with clothes."""
    b.pipe([(x0, y, z), ((x0+x1)/2, y, z-.06), (x1, y, z)], .005, 'rubber', 3)
    x = x0+.12
    while x < x1-.35:
        w, h = b.rng.uniform(.2, .36), b.rng.uniform(.35, .65)
        q = [(x, y, z-.03-h), (x+w, y+.03, z-.03-h), (x+w, y, z-.04), (x, y, z-.04)]
        kind = ('cloth_a', 'cloth_b', 'cloth_c', 'cloth_d', 'cloth_e')[b.rng.integers(5)]
        b.quads(q, kind)
        b.quads(q[::-1], kind)
        x += w+.08


def flat_front(seed):
    def make():
        """A module of a plain apartment block, 3 x 3 m: a window, and a small balcony that each family uses in its own way."""
        b = Build(seed)
        b.box((-1.5, -1.25), (0, .2), (0, F), 'cream')
        b.box((1.2, 1.5), (0, .2), (0, F), 'cream')
        b.box((-.15, .1), (0, .2), (0, F), 'cream')
        b.box((-1.5, 1.5), (0, .2), (2.5, F), 'cream')
        b.box((.1, 1.2), (0, .2), (0, 1.0), 'cream')
        b.box((-1.25, -.15), (.12, .16), (0, 2.5), 'glass')
        b.box((.1, 1.2), (.1, .14), (1.0, 2.5), 'glass')
        for x in (-.7, .65):
            b.beam((x, .1, 0 if x < 0 else 1.0), (x, .1, 2.5), .05, 'clean')
        b.box((.05, 1.25), (-.06, .0), (.94, 1.0), 'boards')
        b.box((-1.5, .05), (-1.0, 0), (-.12, 0), 'cream')
        if seed % 2:
            rail(b, [(-1.45, 0, 0), (-1.45, -.95, 0), (0, -.95, 0), (0, 0, 0)], 'iron', 1.0, .5)
            washing(b, -1.4, -.05, -.5, 1.9)
            b.at(-.2, -.75, 0).lathe([(.1, 0), (.14, .26), (.12, .26), (.01, .2)], 'hollow', 12)
            b.at()
        else:  # closed with glass by its owner
            b.box((-1.5, .05), (-1.0, -.94), (0, .95), 'cream')
            b.box((-1.46, .01), (-.99, -.96), (.95, 2.45), 'glass')
            for x in (-1.46, -.97, -.48, .01):
                b.beam((x, -.97, .95), (x, -.97, 2.45), .05, 'clean')
            b.box((-1.5, .05), (-1.02, 0), (2.45, 2.55), 'clean')
            for s, x in ((-1, -1.48), (1, .03)):
                b.box((x-.02, x+.02), (-.97, 0), (0, 2.45), 'clean')
        b.box((.55, 1.15), (-.3, -.02), (.3, .75), 'galv')
        for z in np.arange(1.1, 2.5, .2) if seed % 3 == 0 else ():
            b.beam((.1, -.03, z), (1.2, -.03, z), .015, 'iron')
        return b
    return make


def flat_ground():
    """The ground floor of the flats, 6 m wide: a fence on the sidewalk line, a car gate, a booth for the guard, and the door behind."""
    b = Build(622)
    for x in (-3, -.2, 2.75):
        b.box((x, x+.25), (0, .3), (0, F), 'cream')
    b.box((-3, 3), (0, .3), (2.6, F), 'cream')
    b.box((-3, 3), (2.9, 3.0), (0, F), 'cream', shade=.6)
    b.box((-2.75, -.2), (.2, .24), (0, 2.6), 'iron')
    for z in np.linspace(.15, 2.5, 12):
        b.box((-2.75, -.2), (.17, .2), (z, z+.06), 'galv')
    b.box((.05, 1.3), (.15, .2), (0, 2.6), 'glass')
    b.box((1.3, 2.75), (.1, .25), (0, 1.0), 'cream')
    b.box((1.3, 2.75), (.15, .2), (1.0, 2.6), 'glass')
    b.board('#c9bda4|#4a3a2c|RESIDENCIAL LOS SAUCES', (.05, -.01, 2.66), (2.75, -.01, 2.66), (.05, -.01, 2.94))
    b.board('#b5352c|#efe9da|NO ESTACIONAR', (-2.3, .16, 1.3), (-.7, .16, 1.3), (-2.3, .16, 1.65))
    b.box((1.9, 2.0), (-.06, 0), (1.2, 1.5), 'rubber')
    return b


def flat_side():
    """The blind side wall of the flats, 3 x 3 m: grey render with streaks, a pipe, and the edge of a slab."""
    b = Build(623)
    b.box((-1.5, 1.5), (0, .2), (0, F), 'boards')
    b.box((-1.5, 1.5), (-.02, 0), (F-.2, F), 'concrete')
    b.pipe([(.9, -.08, 0), (.9, -.08, F)], .05, 'rubber', 8, ends=False)
    b.pipe([(-1.5, -.03, 1.2), (.4, -.03, 1.12), (1.5, -.03, 1.25)], .012, 'rubber', 4, ends=False)
    return b


def flat_top():
    """The edge of the flat roof, 3 m wide, with a low wall, an antenna and a line with clothes."""
    b = Build(624)
    b.box((-1.5, 1.5), (0, .15), (0, 1.0), 'cream')
    b.box((-1.5, 1.5), (-.04, .19), (1.0, 1.06), 'boards')
    b.beam((-1.2, .3, 0), (-1.2, .3, 2.3), .04, 'galv')
    for z in (1.6, 1.85, 2.1):
        b.beam((-1.5, .3, z), (-.9, .3, z), .02, 'galv')
    b.beam((1.3, .5, 0), (1.3, .5, 1.9), .05, 'galv')
    washing(b, -1.2, 1.3, .5, 1.85)
    return b


def half_house():
    """The half that the state builds, 3 x 6 m and two floors, in concrete and block: door, kitchen, stair, bath. The empty half beside it, at +x, belongs to the family."""
    b = Build(625)
    for k in range(2):
        z = k*2.7
        b.box((-3, 0), (-3, 3), (z-.15, z), 'boards')
        b.box((-3, -2.88), (-3, 3), (z, z+2.55), 'block')
        b.box((-.12, 0), (-3, 3), (z, z+2.55), 'block')
        b.box((-2.88, -.12), (2.88, 3), (z, z+2.55), 'block')
        b.box((-2.88, -.12), (-3, -2.88), (z+2.15, z+2.55), 'block')
        b.box((-2.88, -1.9), (-3, -2.88), (z, z+.95), 'block')
        b.box((-1.1, -.12), (-3, -2.88), (z, z+.95 if k else z+2.15), 'block')
        b.box((-1.95, -1.85) if not k else (-2.0, -1.9), (-3, -2.88), (z, z+2.15), 'block')
        window_on(b, -2.37, -3, z+.95, .9, 1.2)
        if k:
            b.box((-1.9, -1.1), (-3, -2.88), (z, z+.95), 'block')
            window_on(b, -1.0, -3, z+.95, 1.4, 1.2)
    b.box((-1.85, -1.1), (-2.98, -2.92), (0, 2.1), 'step_paint')
    b.box((-3.1, 3.1), (-3.1, 3.1), (5.25, 5.4), 'boards')
    for x in (-2.95, -.05, 2.95):
        for y in (-2.95, 2.95):
            b.box((x-.12, x+.12), (y-.12, y+.12), (-.3, 5.25), 'boards')
            for d in (-.05, .05):
                b.beam((x+d, y, 5.4), (x+d+b.rng.normal(0, .03), y, 6.0), .018, 'iron')
    b.box((0, 3.05), (-3.05, 3.05), (-.3, -.02), 'concrete')
    b.beam((0, -2.95, 2.6), (2.95, -2.95, 2.6), .24, 'boards')
    b.beam((0, 2.95, 2.6), (2.95, 2.95, 2.6), .24, 'boards')
    b.board('#8f8a82|#26231f|114', (-.95, -3.02, 1.7), (-.55, -3.02, 1.7), (-.95, -3.02, 1.95))
    return b


def infill(kind):
    def make():
        """What a family puts in the empty half of `half-house`. The origin is that of the house."""
        b = Build(626+len(kind))
        y = -3.0
        if kind == 'brick':  # two floors of hollow brick, a shop below, grilles
            b.box((.02, 2.83), (y+.05, y+.2), (2.72, 5.25), 'hollow')
            b.box((.02, 2.83), (-3, 2.83), (2.6, 2.72), 'boards')
            b.box((2.83, 2.98), (-2.83, 2.83), (0, 5.25), 'hollow')
            b.box((.02, 2.83), (2.7, 2.83), (0, 5.25), 'hollow')
            window_on(b, 1.4, y+.05, 3.6, 1.5, 1.1)
            for x in np.linspace(.7, 2.1, 9):
                b.beam((x, y-.05, 3.55), (x, y-.05, 4.75), .016, 'iron')
            b.box((.02, .35), (y+.05, y+.2), (0, 2.6), 'peach')
            b.box((2.5, 2.83), (y+.05, y+.2), (0, 2.6), 'peach')
            b.box((.35, 2.5), (y+.05, y+.2), (2.2, 2.6), 'peach')
            b.box((.35, 2.5), (y+.12, y+.16), (1.6, 2.2), 'zinc')
            b.box((.35, 2.5), (y-.15, y+.3), (.95, 1.0), 'crate')
            b.box((.35, 2.5), (y+.05, y+.15), (0, .95), 'peach')
            for i in range(12):
                b.box((.45+i*.17, .56+i*.17), (y, y+.1), (1.0, 1.0+b.rng.uniform(.1, .28)), ('louvre_red', 'tower_yellow', 'step_paint', 'clean')[i % 4])
            b.board('#cf9a7a|#5c2a24|BODEGA VALERIA', (.4, y+.04, 2.24), (2.45, y+.04, 2.24), (.4, y+.04, 2.56))
        elif kind == 'timber':  # boards and plywood, a big window, a loft, a sheet roof
            for i in range(14):
                x = .03+i*.2
                lo = 0 if not 4 <= i < 9 else 2.1
                b.box((x, x+.185), (y+.06+.01*(i % 2), y+.1+.01*(i % 2)), (lo, 2.62), 'plywood', shade=b.rng.uniform(.8, 1.12))
            b.box((.85, 1.8), (y+.05, y+.09), (0, 2.1), 'sky_paint')
            b.box((.02, 2.83), (-3, 2.83), (2.6, 2.72), 'boards')
            b.box((.02, 2.83), (y+.06, y+.11), (2.72, 3.6), 'plywood')
            window_on(b, 1.4, y+.06, 3.6, 2.4, 1.0)
            b.box((.02, 2.83), (y+.06, y+.11), (4.7, 5.25), 'plywood')
            b.box((2.86, 2.93), (-2.83, 2.83), (0, 5.25), 'zinc')
            b.box((.02, 2.83), (2.75, 2.83), (0, 5.25), 'zinc')
            b.box((.2, 2.7), (y-.5, y+.05), (2.58, 2.64), 'plywood')
            for i in range(7):
                b.at(.4+i*.36, y-.3, 2.64).lathe([(.08, 0), (.11, .2), (.01, .17)], 'hollow', 10)
            b.at()
            tower_leaves(b, [(.4+i*.36, y-.3, 2.98) for i in range(7)], 150, .16, .09)
        else:  # only an arch of sheet and a yard: a family that is still saving
            b.box((.02, 2.9), (y+.02, y+.06), (0, 1.9), 'rust_sheet')
            b.box((.9, 1.75), (y-.0, y+.02), (0, 1.9), 'lime_paint')
            b.quads([(.0, -2.9, 2.5), (2.9, -2.9, 2.3), (2.9, 1.0, 2.25), (.0, 1.0, 2.5)], 'tarp')
            b.quads([(.0, 1.0, 2.47), (2.9, 1.0, 2.22), (2.9, -2.9, 2.27), (.0, -2.9, 2.47)], 'tarp')
            washing(b, .2, 2.8, 1.8, 2.2)
            b.box((.4, 1.6), (1.9, 2.5), (0, .9), 'hollow')
            b.at(2.3, 2.3, 0).lathe([(.32, 0), (.32, .85), (.01, .85)], 'stall_blue', 18)
            b.at()
            b.rocks([(x, 2.2, 0, .3) for x in (.3, .6, .9)], 'hollow')
        return b
    return make


def tower_leaves(*a):
    from tower import leaves
    leaves(*a)


def show_front():
    """One proud house in a plain row, 12 x 12 m and 20 m high: shops, a party hall with round windows, flats, and the owner's house on the roof. Only the front is painted."""
    b = Build(630)
    x, deep = 6, 12
    floors = [(0, 3.6), (3.6, 9.2), (9.2, 12.4), (12.4, 15.6)]
    top = 15.6
    for s in (-1, 1):  # raw brick in a concrete frame
        b.quads([(s*x, 0, 0), (s*x, deep, 0), (s*x, deep, top), (s*x, 0, top)][::s], 'hollow')
        for z0, z1 in floors:
            b.box(sorted((s*(x-.1), s*(x+.03))), (0, deep), (z1-.3, z1), 'boards')
        for y in (0, 4, 8, 11.7):
            b.box(sorted((s*(x-.1), s*(x+.03))), (y, y+.3), (0, top), 'boards')
    b.quads([(x, deep, 0), (-x, deep, 0), (-x, deep, top), (x, deep, top)], 'hollow')
    b.box((-x, x), (0, deep), (top-.2, top), 'concrete')
    b.box((-x, x), (1.2, 1.3), (0, 3.4), 'stall_sand')  # shops stand back
    for i, x0 in enumerate((-5.6, -1.7, 2.2)):
        b.box((x0, x0+3.3), (1.14, 1.2), (.1, 2.7), 'zinc' if i != 1 else 'glass')
        b.board(('#70408a|#f3e3a8|TELAS EL CÓNDOR', '#2f8a5f|#f3e3a8|CELULARES 77', '#d06f2c|#2a1a3a|TRAJES DE FIESTA')[i], (x0, 1.13, 2.8), (x0+3.3, 1.13, 2.8), (x0, 1.13, 3.3))
    for a in (-5.85, -1.95, 1.95, 5.55):
        b.box((a, a+.3), (-.95, .0-.65), (0, 3.4), 'show_gold')
    out = -1.0
    b.box((-x, x), (out, 1.2), (3.4, 3.7), 'show_gold')
    b.box((-x, x), (out, 0), (3.7, top), 'show_orange')
    d = out-.06
    def steps(cx, cz, size, kind, n=4, turn=1, t=.06):
        """An Andean stepped shape: a pile of bars that get shorter."""
        for i in range(n):
            w = size*(1-i/n)
            z = cz+turn*i*size*.36/n*2
            b.box((cx-w, cx+w), (d-t-.01*i, out), sorted((z, z+turn*size*.72/n)), kind)
    # The party hall: two round windows and a stepped gate between them.
    for s in (-1, 1):
        for r, kind, dd in ((1.75, 'show_violet', .05), (1.5, 'show_gold', .1), (1.28, 'show_glass', .13)):
            b.at(s*3.5, out, 6.45, tip=pi/2).lathe([(r, 0), (r, dd), (.01, dd)], kind, 28)
        b.at()
        for a in np.linspace(0, pi, 5)[:-1]:
            p = np.array([1.28*cos(a), 0, 1.28*sin(a)])
            c = np.array([s*3.5, out-.15, 6.45])
            b.beam(c-p, c+p, .07, 'show_gold')
        steps(s*3.5, 8.45, 1.7, 'show_green', 3)
        steps(s*3.5, 4.5, 1.7, 'show_green', 3, -1)
    b.box((-1.2, 1.2), (d-.06, out), (3.9, 8.0), 'show_violet')
    b.box((-.9, .9), (d-.1, out), (4.1, 7.7), 'show_glass')
    for z in (5.3, 6.5):
        b.box((-.9, .9), (d-.13, out), (z, z+.1), 'show_gold')
    steps(0, 8.0, 1.2, 'show_gold', 4, 1, .12)
    b.box((-x, x), (d-.14, out), (9.1, 9.35), 'show_gold')
    for k, z in enumerate((9.6, 12.8)):
        for i, cx in enumerate((-4.5, -1.5, 1.5, 4.5)):
            b.box((cx-1.0, cx+1.0), (d-.05, out), (z, z+2.4), ('show_violet', 'show_green')[(i+k) % 2])
            b.box((cx-.75, cx+.75), (d-.09, out), (z+.3, z+1.9), 'show_glass')
            steps(cx, z+2.0, .75, 'show_gold', 3, 1, .1)
            b.box((cx-.03, cx+.03), (d-.12, out), (z+.3, z+1.9), 'show_gold')
        for cx in (-3, 0, 3):
            b.box((cx-.22, cx+.22), (d-.12, out), (z-.1, z+2.9), 'show_orange')
            b.box((cx-.12, cx+.12), (d-.16, out), (z, z+2.8), 'show_green')
    b.box((-x-.1, x+.1), (d-.2, .3), (top-.1, top+.25), 'show_gold')
    for i in range(7):
        steps(-5.1+i*1.7, top+.25, .8, 'show_violet' if i % 2 else 'show_green', 3)
    # The owner's house, with a pitched roof.
    z = top
    b.box((-3, 3), (3, 9.5), (z, z+2.7), 'show_green')
    for s in (-1, 1):
        q = [(-3.5, 6.25+s*3.8, z+2.6), (3.5, 6.25+s*3.8, z+2.6), (3.5, 6.25, z+4.4), (-3.5, 6.25, z+4.4)]
        b.quads(q if s < 0 else q[::-1], 'bus_red')
        t = np.array([[(s*3, 3, z+2.7), (s*3, 9.5, z+2.7), (s*3, 6.25, z+4.3)]])
        b.add(t if s > 0 else t[:, ::-1], 'show_green')
        window_on(b, s*1.5, 3, z+.9, 1.2, 1.2)
    b.box((-.45, .45), (2.95, 3), (z, z+2.1), 'show_gold')
    b.at(4.7, 10, z).lathe([(.7, 0), (.72, 1.5), (.3, 1.75), (.01, 1.78)], 'rubber', 20)
    b.at()
    b.board('#70408a|#f3e3a8|SALÓN DE EVENTOS|PRÍNCIPE DEL ANDE', (-1.15, d-.115, 3.95), (1.15, d-.115, 3.95), (-1.15, d-.115, 4.6))
    return b


def camp():
    """A camp under the metro, 9 x 5 m: a tent of tarp, a house of cardboard, mattresses, a cart with all that someone owns, and a fire in a drum."""
    b, n = Build(640), wavy(641)
    def sheet_tent(cx, cy, w, h, deep, kind, turn=0.):
        b.at(cx, cy, 0, turn=turn)
        for s in (-1, 1):
            rows = [[(s*w*(1-t)*(1+.05*sin(5*v)), (v-.5)*deep, h*t-.12*sin(pi*t)*(.6+.8*n(v, t))) for v in np.linspace(0, 1, 7)] for t in np.linspace(0, 1, 5)]
            g = np.array(rows)
            b.sheet(g if s > 0 else g[:, ::-1], kind)
            b.sheet((g[:, ::-1] if s > 0 else g)-(s*.01, 0, .01), kind, shade=.55)
        t = [(-w, deep*.5, 0), (w, deep*.5, 0), (0, deep*.5, h)]
        b.add([t, t[::-1]], kind, shade=.7)
        b.pipe([(0, -deep*.52, h), (0, deep*.52, h)], .02, 'plywood', 5)
        b.at()
    sheet_tent(-3.0, .8, 1.1, 1.5, 2.6, 'tarp', .15)
    sheet_tent(.2, 1.3, .95, 1.25, 2.2, 'hologram', -.2)  # cut from a banner of the avenue
    b.at(3.0, 1.2, 0, turn=.1)
    for x in (-1, .96):
        b.box((x, x+.05), (-.9, .9), (0, 1.25), 'card')
    b.box((-1, 1), (.86, .9), (0, 1.3), 'card')
    b.box((-1.1, 1.1), (-1.05, 1.0), (1.27, 1.31), 'card')
    b.quads([(-1.2, -1.2, 1.33), (1.2, -1.2, 1.33), (1.2, 1.1, 1.4), (-1.2, 1.1, 1.4)], 'tarp')
    b.box((-.9, .2), (-1.0, -.96), (0, 1.0), 'card')
    b.at()
    b.rocks([(3.0-.8, .9, 1.4, .25), (3.7, 1.7, 1.4, .3)], 'rubble')
    for x, y, t, kind in ((-3.0, .4, .15, 'blanket'), (3.1, 1.0, .1, 'sky_paint'), (-.6, -1.2, 1.3, 'blanket')):
        b.at(x, y, 0, turn=t).box((-.4, .4), (-.9, .9), (0, .16), 'clean', shade=.75)
        b.box((-.42, .42), (-.95, .3), (.15, .22), kind)
    b.at(1.6, -1.1, 0).lathe([(.29, 0), (.29, .84), (.27, .84), (.27, .4)], 'iron', 18)
    b.lathe([(.26, .68), (.01, .74)], 'fire', 12)
    b.rocks([(.0, .0, .7, .2), (.1, -.1, .72, .15)], 'iron')
    b.at()
    for a, k in ((.3, 'crate'), (2.2, 'hollow'), (4.0, 'crate')):
        b.box((1.6+1.05*cos(a)-.2, 1.6+1.05*cos(a)+.2), (-1.1+1.05*sin(a)-.18, -1.1+1.05*sin(a)+.18), (0, .38), k)
    b.at(-1.6, -1.6, 0, turn=.5)  # the cart
    b.box((-.35, .35), (-.5, .5), (.35, .4), 'galv')
    for x in (-.35, .35):
        for z in np.linspace(.45, .95, 5):
            b.beam((x, -.5, z), (x, .5, z), .012, 'galv')
    for y in (-.5, .5):
        for z in np.linspace(.45, .95, 5):
            b.beam((-.35, y, z), (.35, y, z), .012, 'galv')
    b.beam((-.35, .62, 1.0), (.35, .62, 1.0), .03, 'louvre_red')
    b.at(-1.6, -1.6, 0)
    b.rocks([(x, y, z, s) for x, y, z, s in ((0, 0, .45, .55), (.1, .2, .8, .5), (-.15, -.2, .8, .45), (0, .05, 1.1, .4))], 'blanket')
    b.at()
    washing(b, -4.3, -1.7, 2.3, 1.75)
    for x in (-4.3, -1.7):
        b.beam((x, 2.3, 0), (x, 2.3, 1.8), .04, 'plywood')
    b.board('#a5845a|#26231f|NO SOMOS BASURA|SOMOS VECINOS', (2.05, -.02, .35), (3.05, .08, .35), (2.05, -.02, .85))
    return b


PIECES = {'flat-balcony': flat_front(631), 'flat-balcony-closed': flat_front(632), 'flat-ground': flat_ground, 'flat-side': flat_side, 'flat-roof-edge': flat_top, 'half-house': half_house,
          'infill-brick': infill('brick'), 'infill-timber': infill('timber'), 'infill-yard': infill('yard'), 'show-front': show_front, 'street-camp': camp}
COARSE.update({n: .8 for n in PIECES}, **{'flat-roof-edge': .3})
