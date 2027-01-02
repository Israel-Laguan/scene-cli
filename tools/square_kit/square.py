"""The open block: paths, beds, the bandstand, the fountain, statues, letters, benches, lamps and two kinds of street. Paths are 0.15 m above the street."""
from math import cos, pi, sin

import numpy as np

from old import COARSE, CURB, Build, bucket, cross, flowers, heap, leaves, orbs, place, rail, sagging, solid, unit, wavy


def ring(b, r0, r1, z0, z1, kind, sides=48, cap=True):
    """A round kerb or floor."""
    b.lathe([(r1, z0), (r1, z1)]+([(r0, z1), (r0, z0)] if r0 > .02 else [(.01, z1)]), kind, sides)


def path():
    """A path through the square, 3 x 3 m: cement tiles in two colours between kerbs of brick. It runs along y. Cross it with `square-centre`."""
    b = Build(1101)
    b.box((-1.5, 1.5), (-1.5, 1.5), (-.2, CURB), 'chess_pink')
    for s in (-1, 1):
        b.box(sorted((s*1.3, s*1.5)), (-1.5, 1.5), (-.2, CURB+.015), 'brick')
    return b


def centre():
    """The round middle of the square, 12 m wide, where the paths meet: rings of tiles, a compass of stone, and a low wall to sit on with four openings."""
    b = Build(1102)
    ring(b, .01, 6.0, -.2, CURB, 'chess_pink', 64)
    ring(b, 4.3, 4.6, CURB-.05, CURB+.012, 'brick', 64)
    ring(b, .01, 2.6, CURB-.05, CURB+.012, 'slab', 48)
    for i in range(8):
        a = i*pi/4
        u, v = np.array([cos(a), sin(a), 0]), np.array([-sin(a), cos(a), 0])
        long = 2.5 if i % 2 == 0 else 1.6
        z = np.array([0, 0, CURB+.016])
        b.quads([z, u*long*.28-v*.16*long/1.6+z, u*long+z, u*long*.28+v*.16*long/1.6+z], 'chess_red' if i % 2 else 'red_stone')
    for q in range(4):  # seats between the openings
        t = np.linspace(q*pi/2+.3, (q+1)*pi/2-.3, 13)
        for r, s in ((5.45, -1), (5.95, 1)):
            g = [[(r*cos(a), r*sin(a), h) for a in t] for h in (0, .5)]
            b.sheet(g if s > 0 else [list(x[::-1]) for x in g], 'pebble', whole=True)
        b.sheet([[(r*cos(a), r*sin(a), .5+.09) for a in t][::-1] for r in (5.38, 6.02)][::1], 'concrete', whole=True)
        for r, s in ((5.38, -1), (6.02, 1)):
            g = [[(r*cos(a), r*sin(a), h) for a in t] for h in (.49, .59)]
            b.sheet(g if s > 0 else [list(x[::-1]) for x in g], 'concrete', whole=True)
        for a in (t[0], t[-1]):
            with place(b, 5.7*cos(a), 5.7*sin(a), 0, a):
                b.box((-.33, .33), (-.05, .05), (0, .6), 'concrete')
    return b


def hedge(b, x0, x1, y0, y1, h=.6, z=.1):
    """A hedge that somebody cuts by hand."""
    n = wavy(70)
    f = lambda p, q: .05*(n(p/4, q/4)-.5)
    kind = 'leaf_a'
    b.box((x0+.05, x1-.05), (y0+.05, y1-.05), (z, z+h-.05), 'dark')
    area = 2*((x1-x0)+(y1-y0))*h+(x1-x0)*(y1-y0)
    m = int(area*230/(1, 2.2, 5)[b.level])
    r = b.rng
    face = r.integers(5, size=m)
    p = np.stack([r.uniform(x0, x1, m), r.uniform(y0, y1, m), r.uniform(z, z+h, m)], 1)
    p[face == 0, 0], p[face == 1, 0], p[face == 2, 1], p[face == 3, 1], p[face == 4, 2] = x0, x1, y0, y1, z+h
    w = np.array([(-1, 0, .3), (1, 0, .3), (0, -1, .3), (0, 1, .3), (0, 0, 1)], float)[face]
    p = p+w*r.uniform(-.04, .05, (m, 1))
    way = unit(r.normal(size=(m, 3)))
    side = unit(np.cross(way, w+r.normal(0, .5, (m, 3))))
    s = .15*(1, 1.5, 2.2)[b.level]*r.uniform(.7, 1.3, (m, 1))
    q = np.stack([p-way*s*.5, p+side*s*.3, p+way*s*.5, p-side*s*.3], 1)
    for j, k in enumerate(('leaf_a', 'leaf_b')):
        e = q[j::2]
        sh = r.uniform(.6, 1.2, len(e))
        for o in (e, e[:, ::-1]):
            b.add(np.concatenate([o[:, [0, 1, 2]], o[:, [0, 2, 3]]]), k, normals=np.repeat(np.tile(unit(w[j::2]), (2, 1))[:, None], 3, 1), shade=np.r_[sh, sh])


def hoops(b, x0, x1, y, z=.3, kind='iron_black'):
    """A low railing of bent steel."""
    for x in np.arange(x0, x1-.2, .42):
        t = np.linspace(0, pi, 7)
        b.pipe([(x+.3-.3*cos(a), y, z+.42*sin(a)**.6) for a in t], .011, kind, 4)


def bed():
    """A garden bed, 6 x 6 m: a painted kerb, hoops of steel, hedges cut by hand, geraniums, dry grass, and a track where people cut the corner."""
    b, n = Build(1103), wavy(71)
    for s in (-1, 1):
        b.box((-3, 3), sorted((s*2.82, s*3)), (-.2, .32), 'band_lime')
        b.box(sorted((s*2.82, s*3)), (-3, 3), (-.2, .32), 'band_lime')
        for k in range(8):
            a = -3+k*.75
            if k % 2:
                b.box((a, a+.75), sorted((s*2.99, s*3.005)), (.1, .325), 'yellow')
    xs = np.linspace(-2.85, 2.85, 21)
    track_ = lambda x, y: np.exp(-((x+y-1.6)/.45)**2)
    b.land(xs, xs, lambda x, y: .2+.12*(n(x/6, y/6)-.5)-.05*track_(x, y), 'soil', shade=lambda x, y: .95+.55*track_(x, y))
    for s in (-1, 1):
        hoops(b, -2.9, 2.6, s*2.91)
    hedge(b, -2.55, -.3, -2.55, -2.05, .55, .2)
    hedge(b, -2.55, -2.05, -2.05, .2, .55, .2)
    hedge(b, .5, 2.55, 2.05, 2.55, .55, .2)
    r = b.rng
    for k, kind in enumerate((('petal_a',), ('petal_c',), ('petal_b',))):
        for _ in range(7):
            x, y = r.uniform(-1.7, .2), -1.5+k*.55+r.normal(0, .08)
            flowers(b, x, y, .36, .17, 16, .04, kind)
    m = int(3200/(1, 2, 5)[b.level])
    p = np.stack([r.uniform(-2.7, 2.7, m), r.uniform(-2.7, 2.7, m)], 1)
    p = p[(track_(p[:, 0], p[:, 1]) < .3) & (p[:, 0]+p[:, 1] > -.5)]
    a = r.uniform(0, pi, len(p))
    h = r.uniform(.1, .26, len(p))*(1, 1.3, 1.8)[b.level]
    d = np.stack([np.cos(a), np.sin(a)], 1)*.014*(1, 2, 4)[b.level]
    o = np.c_[p, np.full(len(p), .18)]
    t = np.stack([o-np.c_[d, 0*a], o+np.c_[d, 0*a], o+np.c_[r.normal(0, .06, (len(p), 2)), h]], 1)
    for w in (t, t[:, ::-1]):
        b.add(w, 'dry_grass', shade=r.uniform(.6, .9, len(w)))
    return b


def tree_bed():
    """A round bed for the big tree of the square, 6 m wide, with a stone edge to sit on. The roots have lifted a slab. Put a ficus or a pepper tree in it."""
    b, n = Build(1104), wavy(72)
    ring(b, 2.5, 3.0, -.2, .45, 'stone_cut', 40)
    ring(b, 2.44, 3.06, .45, .55, 'concrete', 40)
    t = np.linspace(0, 2*pi, 25)
    rows = [[(r*cos(a), r*sin(a), .3+.22*np.exp(-(r/.9)**2)+.07*(n(r/5, a/7)-.5)) for a in t] for r in np.linspace(2.52, .02, 9)]
    b.sheet(rows, 'soil', whole=True)
    for a in np.arange(.3, 6.2, .8):  # roots
        r = np.linspace(.2, b.rng.uniform(1.3, 2.3), 7)
        b.pipe([(q*cos(a+.25*sin(q*2)), q*sin(a+.25*sin(q*2)), .52-.1*q) for q in r], np.linspace(.13, .03, 7), 'old_plank', 7)
    with place(b, 3.5, -.6, .02, tip=.09, roll=.1):
        b.box((-.45, .45), (-.45, .45), (-.05, .12), 'slab')
    b.at()
    leaves(b, [(2*cos(a), 2*sin(a), .4) for a in np.arange(0, 6, .5)], 260, .12, .22)
    for a in (1.9, 2.4):
        bucket(b, 2.76*cos(a), 2.76*sin(a), .55, 'white_plastic', .1, .22)
    return b


def bandstand():
    """The bandstand, 9 m wide with eight sides: a shop under its floor, two stairs, iron posts with lace, a roof of tin with boards inside, and a lantern on top."""
    b = Build(1105)
    R, H = 4.3, 1.5
    t = np.linspace(0, 2*pi, 9)+pi/8
    P = [(cos(a), sin(a)) for a in t]
    for i in range(8):
        (x, y), (u, v) = P[i], P[i+1]
        mid = np.array([x+u, y+v])/2
        turn = np.arctan2(mid[1], mid[0])+pi/2
        w = R*np.hypot(x-u, y-v)
        cx, cy = mid*R
        with place(b, cx, cy, 0, turn):
            shop = i in (5,)  # looks to the front
            b.quads([(-w/2, 0, -.2), (w/2, 0, -.2), (w/2, 0, .5), (-w/2, 0, .5)], 'band_red')
            b.quads([(-w/2, 0, .5), (w/2, 0, .5), (w/2, 0, H), (-w/2, 0, H)], 'clay_red')
            b.box((-w/2, w/2), (-.1, .1), (H-.12, H+.03), 'stone_cut')
            b.box((-w/2, w/2), (-.06, .1), (-.2, .14), 'stone_cut')
            stair = i in (3, 7)
            if i == 6 or i == 1:
                b.box((-.8, .8), (-.03, .05), (.35, H-.15), 'door_blue')
                b.box((-.68, .68), (-.05, .02), (.62, H-.22), 'dark')
                for q in range(9):
                    b.box((-.6+q*.14, -.5+q*.14), (-.07, -.03), (.66, .66+b.rng.uniform(.12, .25)), ('petal_b', 'red_plastic', 'blue_plastic', 'clean')[q % 4])
                b.box((-.85, .85), (-.3, 0), (.54, .6), 'plywood')
            if stair:
                for k in range(8):
                    b.box((-.75, .75), (-.3*(8-k), 0), (-.2, H*(k+1)/8-.0), 'stone_cut')
                for s in (-1, 1):
                    b.beam((s*.8, -2.5, .95), (s*.8, 0, H+.95), .05, 'iron_black')
                    b.beam((s*.8, -2.45, 0), (s*.8, -2.45, .97), .05, 'iron_black')
            for s in ((-1, 1) if stair else (0,)):
                a, c = (-w/2, w/2) if not stair else sorted((s*.8, s*w/2))
                for h in (H+.15, H+.95):
                    b.box((a, c), (-.02, .02), (h-.02, h+.02), 'teal')
                for q in np.arange(a+.1, c, .16):
                    b.rod((q, 0, H+.1), (q, 0, H+.95), .011, 'teal', 4)
            T = H+3.1
            b.box((-w/2, w/2), (-.05, .05), (T-.05, T+.14), 'teal')
            for s in (-1, 1):  # lace under the beam
                for k in range(5):
                    a = k/5*pi/2
                    c_ = (k+1)/5*pi/2
                    o = lambda q: (s*(w/2-.9*(1-sin(q))), 0, T-.05-.85*(1-sin(pi/2-q)))
                    b.beam(o(a), o(c_), .035, 'teal')
                for k in (.25, .5):
                    b.beam((s*w/2, 0, T-k), (s*(w/2-k), 0, T), .025, 'teal')
            b.quads([(-w/2*1.17, -.62, T-.04), (w/2*1.17, -.62, T-.04), (w/2*1.17, -.62, T+.16), (-w/2*1.17, -.62, T+.16)], 'teal')
        b.at(R*x, R*y, H).lathe([(.16, 0), (.16, .25), (.08, .35), (.065, 2.7), (.12, 2.85), (.12, 3.1)], 'teal', 12)
        b.at()
        o, z0, z1 = R*1.17, T+.1, T+1.75
        rows = [[(x*r, y*r, h), (u*r, v*r, h)] for r, h in ((o, z0), (R*.55, z0+.75), (.5, z1))]
        b.sheet(rows, 'rust_sheet' if i in (2, 5) else 'zinc', smooth=False, whole=True)
        low = [[(u*r, v*r, h-.12), (x*r, y*r, h-.12)] for r, h in ((o, z0), (R*.55, z0+.75), (.5, z1))]
        b.sheet(low, 'plywood', smooth=False, whole=True)
        b.add([((0, 0, H), (x*R, y*R, H), (u*R, v*R, H))], 'chess_red')
    b.at(0, 0, H+4.8).lathe([(.5, 0), (.5, .6), (.75, .65), (.1, 1.2), (.05, 1.7), (.01, 1.75)], 'teal', 8)
    b.at(0, 0, H+4.2).lathe([(.01, -.1), (.13, 0), (.13, .12), (.01, .2)], 'globe', 10)
    b.at()
    b.rod((0, 0, H+4.3), (0, 0, H+4.8), .015, 'rubber', 4)
    return b


def fountain():
    """The fountain, 7 m wide: a pool of four lobes with pebbles outside and blue paint inside, green water, and two bowls in worn gold."""
    b = Build(1106)
    t = np.linspace(0, 2*pi, 65)
    lobe = lambda a: 2.55+.75*abs(cos(2*a))**.8
    def line(off, z):
        return [((lobe(a)+off)*cos(a), (lobe(a)+off)*sin(a), z) for a in t]
    b.sheet([line(.3, -.2), line(.3, .46)], 'pebble', whole=True)
    b.sheet([line(.36, .44), line(.36, .55)], 'concrete', whole=True)
    b.sheet([line(.36, .55), line(-.06, .55)], 'concrete', whole=True)
    b.sheet([line(-.06, .55), line(-.06, .46)], 'concrete', whole=True)
    b.sheet([line(0, .5), line(0, .02)], 'pool_blue', whole=True)
    b.sheet([line(0, .02), [(.01*cos(a), .01*sin(a), .02) for a in t]], 'pool_blue', whole=True)
    b.sheet([line(0, .27), [(.01*cos(a), .01*sin(a), .27) for a in t]], 'green_water', whole=True)
    b.sheet([line(-.01, .33), line(-.01, .29)], 'concrete', whole=True, shade=1.3)
    b.lathe([(.95, 0), (.95, .5), (.7, .62), (.5, .8)], 'stone_cut', 8)
    b.lathe([(.34, .8), (.22, 1.1), (.3, 1.3), (.5, 1.42), (1.15, 1.62), (1.25, 1.78), (1.18, 1.78), (.9, 1.66), (.2, 1.62)], 'gold', 28)
    b.lathe([(1.1, 1.72), (.01, 1.72)], 'green_water', 28)
    b.lathe([(.16, 1.6), (.13, 2.0), (.2, 2.15), (.6, 2.3), (.66, 2.4), (.6, 2.4), (.12, 2.32), (.1, 2.5), (.2, 2.65), (.16, 2.85), (.01, 3.05)], 'gold', 20)
    for a in np.arange(.2, 6.2, .52):  # what still drips
        b.pipe([(1.2*cos(a), 1.2*sin(a), 1.76), (1.33*cos(a), 1.33*sin(a), 1.55), (1.4*cos(a), 1.4*sin(a), .9), (1.43*cos(a), 1.43*sin(a), .27)], .008, 'clear', 4)
    for a in np.arange(pi/4, 6.3, pi/2):
        b.rod((lobe(a)*.93*cos(a), lobe(a)*.93*sin(a), .05), (lobe(a)*.9*cos(a), lobe(a)*.9*sin(a), .62), .018, 'galv', 5)
    b.box((3.3, 4.0), (-3.3, -2.8), (0, .08), 'galv')
    leaves(b, [(2.2*cos(a), 2.2*sin(a), .29) for a in (1, 1.3, 4.1)], 40, .09, .12)
    return b


def plinth(b, w, h, kind='band_lime', base='stone_cut'):
    b.box((-w*.85, w*.85), (-w*.85, w*.85), (-.1, .22), base)
    b.box((-w*.7, w*.7), (-w*.7, w*.7), (.22, .4), base)
    b.extrude([(-w*.58, .4), (w*.58, .4), (w*.5, h-.16), (-w*.5, h-.16)], -w*.5, w*.5, kind, axis='y')
    b.box((-w*.62, w*.62), (-w*.62, w*.62), (h-.16, h), base)


def head(b, z, s=1., kind='bronze'):
    """A face that is only hinted at: forehead, nose, chin, ears and neck."""
    with place(b, 0, 0, z, size=(s, s, s)):
        b.lathe([(.085, -.14), (.075, -.02)], kind, 12)
        with place(b, 0, .0, .13, size=(.86, 1.05, 1.25)):
            orbs(b, [(0, 0, 0)], .125, kind)
        with place(b, 0, -.05, .05, size=(.8, .8, 1.)):
            orbs(b, [(0, 0, 0)], .085, kind)
        b.extrude([(-.13, .19), (-.165, .1), (-.11, .09), (-.1, .19)], -.016, .016, kind)
        for q in (-1, 1):
            with place(b, q*.105, .01, .12, size=(.35, .7, 1.1)):
                orbs(b, [(0, 0, 0)], .04, kind)
        b.box((-.075, .075), (-.135, -.1), (.168, .186), kind)


def bust():
    """A bust on a cracked plinth: a miner with a helmet and a lamp, for the people who did not come back in 2052."""
    b = Build(1107)
    ring(b, .01, 1.7, -.1, .2, 'brick', 8)
    ring(b, .01, 1.55, .15, .24, 'soil', 8)
    b.at(0, 0, .1)
    with place(b, 0, 0, .1):
        plinth(b, .95, 2.1)
    b.at()
    with place(b, 0, 0, 2.2):
        with place(b, 0, .02, .2, size=(1.55, .85, 1.)):
            b.lathe([(.2, -.2), (.24, 0), (.23, .1), (.12, .22), (.06, .27)], 'bronze', 20)
        head(b, .58, 1.35)
        b.at(0, 0, .0)
        with place(b, 0, .01, 3.0, size=(1., 1.18, 1.)):
            b.lathe([(.2, -.02), (.16, 0), (.155, .05), (.12, .13), (.01, .165)], 'bronze', 18)
    b.at(0, -.2, 3.07, tip=pi/2).lathe([(.05, -.05), (.05, .02), (.01, .02)], 'bronze', 10)
    b.at()
    b.board('#6a5a3c|#d9c68c|A LOS MINEROS|2052|NO LOS OLVIDAMOS', (-.36, -.505, 1.0), (.36, -.505, 1.0), (-.36, -.5, 1.5))
    for a in np.linspace(3.5, 5.9, 6):
        flowers(b, 1.25*cos(a), 1.25*sin(a), .32, .18, 26, .04, ('petal_a', 'petal_b'))
    leaves(b, [(1.2*cos(a), 1.2*sin(a), .32) for a in np.arange(0, 6.2, .5)], 300, .13, .12)
    with place(b, .3, -.78, .32, tip=-.5):
        t = np.linspace(0, 2*pi, 13)
        b.pipe([(.17*cos(a), 0, .17+.17*sin(a)) for a in t], .035, 'leaf_a', 6)
        orbs(b, [(.17*cos(a), -.03, .17+.17*sin(a)) for a in t[:-1]], .03, 'petal_a')
    return b


def saint():
    """Saint Peter of the fishermen, 2 m high on a plinth like a boat's bow: a robe, a beard, two keys, and a net with fish over his arm."""
    b = Build(1108)
    b.extrude([(-1.0, -.9), (0, -1.75), (1.0, -.9), (.85, .9), (-.85, .9)], -.1, .25, 'stone_cut', axis='z')
    b.extrude([(-.72, -.6), (0, -1.25), (.72, -.6), (.62, .66), (-.62, .66)], .25, 1.55, 'sky', axis='z')
    b.extrude([(-.8, -.65), (0, -1.36), (.8, -.65), (.7, .74), (-.7, .74)], 1.55, 1.68, 'lime', axis='z')
    b.at(0, .05, 1.68)
    K, R = 'render_white', 'render_white'
    t = np.linspace(0, 2*pi, 33)
    rows = []
    for z, r in ((0, .36), (.25, .33), (.6, .29), (.95, .25), (1.2, .27), (1.4, .24), (1.5, .1)):  # a robe with folds
        fold = .035*(1-z/1.5)
        rows.append([((r+fold*cos(9*a))*1.1*cos(a), (r+fold*cos(9*a))*.85*sin(a), z) for a in t])
    b.sheet(rows, R, whole=True)
    b.pipe([(.24, -.12, .1), (.27, -.16, .8), (.1, -.22, 1.35), (-.2, -.1, 1.46)], .06, 'cloth_b', 8)
    b.pipe([(.27, 0, 1.36), (.42, -.06, 1.08), (.3, -.3, 1.02)], [.1, .09, .05], R, 10)
    b.pipe([(-.27, 0, 1.36), (-.44, -.05, 1.08), (-.36, -.34, 1.15)], [.1, .09, .05], R, 10)
    with place(b, 0, 0, 1.62):
        head(b, 0, 1.0, K)
        with place(b, 0, -.085, .0, size=(.9, .6, 1.3)):
            orbs(b, [(0, 0, 0)], .09, 'galv')
        with place(b, 0, .03, .17, size=(1., 1.05, 1.)):
            orbs(b, [(0, 0, 0)], .118, 'galv')
    for i in (0, 1):  # keys
        with place(b, .3+.05*i, -.36, 1.0, tip=.2, roll=.25-.5*i):
            b.beam((0, 0, 0), (0, 0, -.5), .03, 'gold')
            b.pipe([(.07*cos(a), 0, .07+.07*sin(a)) for a in t[::4]], .015, 'gold', 5)
            b.box((0, .1), (-.015, .015), (-.5, -.4), 'gold')
    for i in range(7):  # a net
        u = -.5+i*.05
        b.pipe([(u, -.34+.01*i, 1.12), (u-.06, -.38, .7), (u+.02*i-.06, -.36, .3)], .008, 'rubber', 3)
    for z in np.arange(.35, 1.1, .1):
        b.pipe([(-.56, -.36, z), (-.38, -.42, z-.03), (-.2, -.36, z)], .008, 'rubber', 3)
    b.at()
    for i, (x, z) in enumerate(((-.5, 2.1), (-.36, 2.25), (-.44, 2.4))):
        with place(b, x, -.36, z, roll=.5-i*.4, size=(1, .4, .45)):
            orbs(b, [(0, 0, 0)], .125, 'fish')
    b.board('#7c9fb5|#f0ead8|SAN PEDRO', (.03, -1.245, .75), (.7, -.63, .75), (.03, -1.245, 1.05))
    for x in (-.62, .62):
        bucket(b, x, -1.25, 0, 'white_plastic', .13, .28)
        flowers(b, x, -1.25, .42, .2, 50, .045)
    return b


def flagpoles():
    """Three flagpoles, 7 m high, with two flags. The rope of the third is broken."""
    b, n = Build(1109), wavy(73)
    b.box((-2.6, 2.6), (-.5, .5), (-.1, .35), 'pebble')
    b.box((-2.68, 2.68), (-.58, .58), (.35, .44), 'concrete')
    for i, x in enumerate((-1.9, 0, 1.9)):
        top = 7.6 if i == 1 else 7.0
        b.at(x, 0, .44).lathe([(.13, 0), (.13, .04), (.05, .06), (.045, 3.5), (.032, top-.5), (.01, top-.5)], 'clean', 10)
        b.at(x, 0, top-.02).lathe([(.01, -.06), (.06, 0), (.01, .06)], 'gold', 8)
        b.at()
        b.rod((x+.07, -.02, 1.3), (x+.05, -.02, top-.1), .006, 'white_plastic', 3)
        if i == 2:
            sagging(b, (x+.06, -.03, top-.2), (x+.4, -.1, 4.4), 'white_plastic', .006, .1)
            continue
        bands = ('petal_a', 'clean', 'petal_d') if i == 1 else ('blue_plastic', 'petal_b', 'blue_plastic')
        w, h = 1.7, 1.1
        u = np.linspace(0, 1, 12)
        for k, kind in enumerate(bands):
            rows = []
            for v in (k/3, (k+1)/3):
                rows.append([(x+.06+w*q*.82, .25*q*sin(q*7+i), top-.15-h+v*h-.5*q**1.5+.06*sin(q*9)) for q in u])
            rows = np.array(rows)
            b.sheet(rows, kind, whole=True)
            b.sheet(rows[:, ::-1]+(0, .006, 0), kind, whole=True)
    return b


STROKES = {'V': [[(0, 1), (.45, 0), (.9, 1)]], 'I': [[(.3, 0), (.3, 1)]], 'E': [[(.8, 1), (.1, 1), (.1, 0), (.8, 0)], [(.1, .52), (.65, .52)]], 'J': [[(.7, 1), (.7, .22), (.55, .04), (.25, .04), (.08, .2)]], 'A': [[(0, 0), (.45, 1), (.9, 0)], [(.2, .33), (.7, .33)]],
           'L': [[(.1, 1), (.1, 0), (.75, 0)]], 'S': [[(.8, .85), (.62, 1), (.25, 1), (.1, .85), (.12, .62), (.3, .52), (.6, .47), (.8, .35), (.78, .14), (.6, 0), (.25, 0), (.08, .15)]], 'F': [[(.8, 1), (.1, 1), (.1, 0)], [(.1, .52), (.65, .52)]],
           'O': [[(.3, 0), (.6, 0), (.84, .22), (.84, .78), (.6, 1), (.3, 1), (.06, .78), (.06, .22), (.3, 0), (.34, 0)]], 'R': [[(.1, 0), (.1, 1), (.58, 1), (.78, .88), (.78, .65), (.58, .52), (.1, .52)], [(.42, .52), (.82, 0)]]}


def letter(b, c, x, y, z, high, kind, deep=.38, w=.24):
    """A letter of thick strokes with mitred corners."""
    for k_, stroke in enumerate(STROKES[c]):
        y += .008*k_
        p = np.array(stroke, float)*(high*.8, high-w)+(x, z+w/2)
        d = unit(np.diff(p, axis=0))
        n = np.stack([-d[:, 1], d[:, 0]], 1)
        m = np.concatenate([n[:1], unit(n[:-1]+n[1:]), n[-1:]])
        k = np.r_[1, 1/np.clip((m[1:-1]*n[1:]).sum(1), .5, 1), 1]
        l, r = p+m*(k*w/2)[:, None], p-m*(k*w/2)[:, None]
        at = lambda q, v: (q[0], v, q[1])
        for i in range(len(p)-1):
            b.quads([at(r[i], y), at(r[i+1], y), at(l[i+1], y), at(l[i], y)], kind)
            b.quads([at(l[i], y+deep), at(l[i+1], y+deep), at(r[i+1], y+deep), at(r[i], y+deep)], kind)
            b.quads([at(l[i], y), at(l[i+1], y), at(l[i+1], y+deep), at(l[i], y+deep)], 'clean')
            b.quads([at(r[i], y+deep), at(r[i+1], y+deep), at(r[i+1], y), at(r[i], y)], 'clean')
        for i, f in ((0, 1), (-1, -1)):
            q = [at(l[i], y), at(l[i], y+deep), at(r[i], y+deep), at(r[i], y)]
            b.quads(q[::f], 'clean')


def letters():
    """The name of the town in letters as high as a child, 11 m long, each in its own colour: VIEJA above, LAS FLORES in front."""
    b = Build(1110)
    kinds = ('red_plastic', 'kiosk_yellow', 'teal', 'blue_sign', 'orange_paint', 'petal_d', 'bench_green')
    b.box((-5.7, 5.7), (-.15, .7), (-.1, .35), 'band_lime')
    b.box((-3.4, 3.4), (.7, 1.5), (-.1, 1.55), 'band_lime')
    b.box((-5.75, 5.75), (-.2, .72), (.35, .42), 'concrete')
    b.box((-3.45, 3.45), (.68, 1.55), (1.55, 1.62), 'concrete')
    x = -5.45
    for i, c in enumerate('LAS FLORES'):
        if c != ' ':
            letter(b, c, x, .05, .42, 1.25, kinds[(i*3) % 7])
        x += {' ': .55, 'L': 1.06, 'F': 1.06}.get(c, 1.17)
    x = -2.45
    for i, c in enumerate('VIEJA'):
        letter(b, c, x, .9, 1.62, 1.15, kinds[(i*3+2) % 7], .34)
        x += .72 if c == 'I' else 1.07
    for x, z, r in ((-4.9, .75, .09), (1.1, 1.1, .07), (4.3, .9, .08)):  # stickers
        b.box((x, x+r*1.5), (.03, .05), (z, z+r), 'clean')
    flowers(b, -5.3, -.5, .15, .25, 50, .05)
    flowers(b, 5.2, -.5, .15, .25, 50, .05)
    return b


def iron_bench():
    """An old bench with iron ends and a slat of another colour, and beside it a bin that is always full."""
    b = Build(1111)
    for x in (-.85, .85):
        K = 'iron_black'
        b.pipe([(x, -.34, 0), (x, -.3, .22), (x, -.32, .42), (x, -.05, .4), (x, .2, .42), (x, .3, .7), (x, .36, .95)], .028, K, 6)
        b.pipe([(x, .32, 0), (x, .2, .2), (x, .2, .42)], .028, K, 6)
        b.pipe([(x, -.33, .42), (x, -.36, .6), (x, -.25, .66), (x, .24, .66)], .024, K, 6)
        t = np.linspace(0, 1.6*pi, 11)
        b.pipe([(x, -.05+.1*(1-q/9)*cos(q), .2+.1*(1-q/9)*sin(q)) for q in t], .014, K, 5)
    for i, y in enumerate((-.28, -.17, -.06, .05, .16)):
        b.box((-.98, .98), (y-.045, y+.045), (.43, .46), 'bench_green' if i != 2 else 'old_plank')
    for i, (y, z) in enumerate(((.245, .56), (.285, .69), (.325, .82), (.35, .93))):
        with place(b, 0, y, z, tip=-.28):
            b.box((-.98, .98), (-.015, .015), (-.045, .045), 'bench_green')
    with place(b, 1.6, .05):
        b.rod((0, .2, 0), (0, .2, 1.05), .03, 'iron_black', 6)
        with place(b, 0, 0, .35, tip=.06):
            b.lathe([(.17, 0), (.2, .55), (.19, .55), (.15, .1)], 'orange_sheet', 12)
            b.lathe([(.19, .5), (.01, .5)], 'dark', 12)
        orbs(b, [(0, 0, .9), (.1, .05, .94), (-.1, -.03, .93), (.02, -.1, .95), (-.03, .09, .99)], .09, 'white_plastic', .8)
        orbs(b, [(.28, -.15, .07), (-.2, -.25, .05)], .07, 'card', .8)
        b.board('#cf742c|#efe9da|BASURA', (-.12, -.215, .6), (.12, -.215, .6), (-.12, -.215, .7))
    return b


def lamp():
    """A lamp of cast iron with three globes, 4.2 m high. One globe is broken, and above them sits a box with a sensor and a small panel."""
    b = Build(1112)
    K = 'iron_black'
    b.lathe([(.26, 0), (.26, .1), (.19, .16), (.17, .5), (.2, .55), (.1, .7), (.07, .8), (.055, 3.1), (.09, 3.16), (.05, 3.25), (.04, 3.75)], K, 14)
    for i in range(3):
        a = i*2*pi/3-.5
        u = np.array([cos(a), sin(a), 0])
        b.pipe([np.array([0, 0, 3.15])+u*.04, np.array([0, 0, 3.02])+u*.28, np.array([0, 0, 3.12])+u*.5, np.array([0, 0, 3.3])+u*.52], .022, K, 6)
        with place(b, u[0]*.52, u[1]*.52, 3.28):
            b.lathe([(.05, 0), (.1, .05), (.1, .08)], K, 10)
            if i == 2:
                b.lathe([(.1, .08), (.17, .17)], 'globe', 10)
                continue
        orbs(b, [(u[0]*.52, u[1]*.52, 3.53)], .19, 'globe')
    with place(b, 0, 0, 3.75):
        b.lathe([(.08, 0), (.1, .06), (.1, .1)], K, 10)
    orbs(b, [(0, 0, 4.02)], .2, 'globe')
    b.box((-.1, .1), (-.16, -.05), (2.5, 2.8), 'clean')
    with place(b, 0, .12, 2.9, tip=.5):
        b.box((-.22, .22), (0, .3), (0, .02), 'solar')
    b.box((-.11, .11), (-.064, -.058), (1.5, 1.8), 'clean')
    b.board('#d8d4c6|#9c2f2a|SE BUSCA|PERRO', (-.1, -.07, 1.5), (.1, -.07, 1.5), (-.1, -.07, 1.8))
    return b


def cobble_street():
    """An old street, 6 x 6 m: river stones in earth that sink where wheels run, a gutter of flat stones in the middle, and a high kerb at each side. It runs along y."""
    b, n = Build(1113), wavy(74)
    xs, ys = np.linspace(-3, 3, 41), np.linspace(-3, 3, 13)
    f = lambda x, y: .09-.05*np.exp(-(x/.5)**2)-.03*np.exp(-((abs(x)-1.4)/.25)**2)+.025*(n(x/6, y/6)-.5)*np.minimum(1, (3-abs(y))*2)
    for a, c, k in ((-3, -.3, 'cobble'), (-.3, .3, 'slab'), (.3, 3, 'cobble')):
        q = xs[(xs >= a-.01) & (xs <= c+.01)]
        b.land(np.unique(np.r_[a, q, c]), ys, f, k)
    b.box((-3, 3), (-3, 3), (-.2, .03), 'pebble')  # no gap where two pieces meet
    for e, along in ((xs, lambda u, s: (u, s*3)), (ys, lambda u, s: (s*3, u))):  # its four sides
        for s in (-1, 1):
            p = np.array([along(u, s) for u in e])
            top = np.c_[p, [float(f(*q)) for q in p]]
            low = top*(1, 1, 0)-(0, 0, .1)
            g = np.stack([low, top])
            b.sheet(g if (s < 0) == (e is xs) else g[:, ::-1], 'pebble', whole=True)
    return b


def broken_street():
    """The same street in new concrete, 6 x 6 m, that they already opened for a pipe: slabs, a trench with a patch, an iron drain, and a heap of rubble with a cone."""
    b = Build(1114)
    for x0, x1, y0, y1 in ((-3, 0, -3, 0), (0, 3, -3, 0), (-3, 0, 0, 3), (0, 3, 0, 3)):
        if (x0, y0) == (0, 0):
            b.box((x0, 1.1), (y0+.01, y1), (-.25, 0), 'concrete')
            b.box((2.2, x1), (y0+.01, y1), (-.25, 0), 'concrete')
            b.box((1.1, 2.2), (1.7, y1), (-.25, -.015), 'boards', shade=.75)
            continue
        b.box((x0+.01, x1-.01), (y0+.01, y1-.01), (-.25, 0), 'concrete', shade=b.rng.uniform(.9, 1.05))
    b.box((-3, 3), (-3, 3), (-.3, -.03), 'dark')
    b.box((1.1, 2.2), (.02, 1.7), (-.3, -.02), 'dirt', shade=.8)
    b.rocks([(b.rng.uniform(1.15, 2.1), b.rng.uniform(.1, 1.6), -.03, b.rng.uniform(.05, .18)) for _ in range(22)], 'rubble')
    with place(b, 2.55, .8):
        xs = np.linspace(-.5, .5, 9)
        b.land(xs, np.linspace(-.9, .9, 11), lambda x, y: .42*np.clip(1-(x/.5)**2-(y/.9)**2, 0, 1), 'dirt')
        b.rocks([(b.rng.normal(0, .2), b.rng.normal(0, .38), .25, b.rng.uniform(.12, .34)) for _ in range(20)], 'concrete')
    with place(b, 1.0, 1.9):
        b.box((-.17, .17), (-.17, .17), (0, .03), 'rubber')
        b.lathe([(.13, .03), (.085, .25)], 'orange_paint', 14)
        b.lathe([(.085, .25), (.06, .38)], 'clean', 14)
        b.lathe([(.06, .38), (.025, .56), (.01, .56)], 'orange_paint', 14)
    b.box((-2.9, -2.2), (-.35, .35), (-.02, .012), 'iron')
    for y in np.linspace(-.28, .28, 7):
        b.box((-2.85, -2.25), (y-.022, y+.022), (.01, .02), 'dark')
    b.at(-.9, -1.6, 0).lathe([(.36, 0), (.36, .012), (.01, .012)], 'iron', 20)
    b.at()
    return b


PIECES = {'square-path': path, 'square-centre': centre, 'square-bed': bed, 'tree-bed': tree_bed, 'bandstand': bandstand, 'lobed-fountain': fountain, 'bust': bust, 'saint-peter': saint, 'flagpoles': flagpoles, 'town-letters': letters,
          'iron-bench': iron_bench, 'globe-lamp': lamp, 'cobble-street': cobble_street, 'broken-street': broken_street}
COARSE.update({'bandstand': .7, 'flagpoles': .45, 'globe-lamp': .35, 'iron-bench': .38, 'bust': .5, 'saint-peter': .4, 'square-bed': .6})
