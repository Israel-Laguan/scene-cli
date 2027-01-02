"""Mining towns, the old works, signs and fences, and pieces of the high Andes. See pieces.py."""
from math import cos, pi, sin

import numpy as np

from pieces import rail, wavy
from solid import Build, rgb


def window(b, x, y, z, w, h, side=-1, cross=True):
    """A white sash window on a wall that looks to -y, or to +y."""
    f = lambda d: sorted((y, y+side*d))
    b.box((x-w/2-.08, x+w/2+.08), f(.05), (z-.08, z+h+.08), 'white')
    b.box((x-w/2, x+w/2), f(.06), (z, z+h), 'glass')
    if cross:
        b.box((x-.03, x+.03), f(.08), (z, z+h), 'white')
        b.box((x-w/2, x+w/2), f(.08), (z+h/2-.03, z+h/2+.03), 'white')


def sheet_roof(b, x, y, low, rise, over=.5, kind='zinc', gone=()):
    """A roof with two slopes and its ridge along x, made of strips 2 m wide. Some may be gone."""
    (x0, x1), (y0, y1) = x, y
    mid, k = (y0+y1)/2, rise/((y1-y0)/2)
    n = max(1, round((x1-x0+2*over)/2))
    xs = np.linspace(x0-over, x1+over, n+1)
    for i in range(n):
        for s, edge in ((-1, y0-over), (1, y1+over)):
            if (i, s) in gone:
                continue
            a, c = (xs[i], edge, low-over*k+.06), (xs[i+1], edge, low-over*k+.06)
            d, e = (xs[i+1], mid, low+rise+.06), (xs[i], mid, low+rise+.06)
            q = [a, c, d, e] if s < 0 else [c, a, e, d]
            b.quads(q, kind)
            b.quads([tuple(np.array(p)-(0, 0, .04)) for p in q[::-1]], kind, shade=.55)


def gable(b, x, y0, y1, low, rise, kind, side):
    t = np.array([[(x, y0, low), (x, y1, low), (x, (y0+y1)/2, low+rise)]], float)
    b.add(t if side > 0 else t[:, ::-1], kind)


def company_block():
    """A block of a company town, 24 x 9 m, four storeys, sea green with white windows, wooden galleries and stairs behind."""
    b = Build(60)
    x, y, floor, rows = 12, 4.5, 2.9, 4
    top = .8+floor*rows
    b.box((-x-.1, x+.1), (-y-.1, y+.1), (-1.5, .8), 'concrete')
    b.box((-x, x), (-y, y), (.8, top), 'plaster')
    for s in (-1, 1):
        gable(b, s*x, -y, y, top, 2.0, 'plaster', s)
    sheet_roof(b, (-x, x), (-y, y), top, 2.0)
    for k in range(rows):
        z = .8+k*floor
        for q in np.linspace(-10.5, 10.5, 8):
            if k or abs(q-1.5) > .1:
                window(b, q, -y, z+.95, .95, 1.35)
            window(b, q, y, z+.95, .8, 1.2, 1, False)
        for s in (-1, 1):
            for q in (-2, 2):
                b.box(sorted((s*x, s*(x+.05))), (q-.5, q+.5), (z+.9, z+2.3), 'white')
                b.box(sorted((s*x, s*(x+.06))), (q-.42, q+.42), (z+1.0, z+2.2), 'glass')
        b.box((-x-.03, x+.03), (-y-.05, y+.05), (z-.08, z+.06), 'white')
        if k:
            b.box((-8, 8), (y, y+1.5), (z-.12, z), 'wood')
            rail(b, [(-8, y+1.45, z), (8, y+1.45, z)], 'white', 1.0, 2)
            b.box((-.45, .45), (y, y+.05), (z, z+2.1), 'wood')
            a = 1 if k % 2 else -1
            lo, hi = np.array([a*7.4, y+2.2, z-floor]), np.array([a*2.6, y+2.2, z])
            for d in (-.5, .5):
                b.beam(lo+(0, d, 0), hi+(0, d, 0), .08, 'wood', .28)
                b.beam(lo+(0, d, 1), hi+(0, d, 1), .07, 'white')
            for t in np.linspace(.04, .98, 13):
                c = lo+(hi-lo)*t
                b.box((c[0]-.15, c[0]+.15), (c[1]-.5, c[1]+.5), (c[2]-.02, c[2]+.03), 'wood')
            b.box((-8, 8), (y+1.5, y+2.8), (z-.12, z), 'wood') if k == rows-1 else b.box(sorted((a*2.7, a*.9)), (y+1.5, y+2.8), (z-.12, z), 'wood')
    for q in (-8, -2.6, 2.6, 8):
        b.beam((q, y+1.45, 0), (q, y+1.45, top-floor), .16, 'wood')
    b.box((1.0, 2.0), (-y-.06, -y), (.8, 3.0), 'wood')
    b.box((.6, 2.4), (-y-1.3, -y), (.55, .8), 'concrete')
    b.box((.5, 2.5), (-y-1.3, -y), (3.1, 3.2), 'zinc')
    for i in range(3):
        b.box((.6, 2.4), (-y-1.6-i*.3, -y-1.3-i*.3), (-.2, .55-.2*(i+1)+.1), 'concrete')
    b.board('#6e7f6a|#e3dcc6|BLOQUE 12', (4.0, -y-.07, 3.35), (6.4, -y-.07, 3.35), (4.0, -y-.07, 3.8))
    return b


def outdoor_stair():
    """The main street of a town on a slope: a flight of worn concrete steps, 6 m wide, that climbs 6 m in 12 m. One flight follows the other."""
    b = Build(61)
    n = 36
    for i in range(n):
        z, y = 6*(i+1)/n, -6+12*i/n
        w = b.rng.normal(0, .015)
        b.quads([(-3, y+w, z), (3, y-w, z), (3, y+12/n, z), (-3, y+12/n, z)], 'concrete', shade=b.rng.uniform(.9, 1.1))
        b.quads([(-3, y+w, z-6/n), (3, y-w, z-6/n), (3, y-w, z), (-3, y+w, z)], 'concrete', shade=.8)
    for s in (-1, 1):
        b.extrude([(-6, -.6), (6, -.6), (6, 6.3), (-6, .3)], *sorted((s*3, s*3.35)), 'concrete')
        for h in (.35, .75, 1.1):
            b.beam((s*3.17, -6, .3+h-.05), (s*3.17, 6, 6.3+h-.05), .05, 'white')
        for y in np.linspace(-5.8, 5.8, 7):
            b.beam((s*3.17, y, 3.3+y/2), (s*3.17, y, 4.4+y/2), .07, 'white')
    b.beam((0, -6, 1.1), (0, 6, 7.1), .06, 'white')
    for y in np.linspace(-5.8, 5.8, 7):
        b.beam((0, y, 3+y/2), (0, y, 4.1+y/2), .06, 'white')
    b.rocks([(s*b.rng.uniform(1.5, 2.9), y, 3.15+y/2, b.rng.uniform(.06, .2)) for s in (-1, 1) for y in b.rng.uniform(-5.5, 5.5, 12)], 'rubble')
    return b


def high_house():
    """A house of a high mining town, 6 x 5 m: mud blocks, a strip of bare brick, and a tin roof that stones hold down."""
    b = Build(62)
    for y, s in ((-2.5, -1), (2.5, 1)):
        q = [(-3, y, 0), (3, y, 0), (3, y, 2.4), (-3, y, 2.4)]
        b.quads(q if s < 0 else q[::-1], 'adobe')
    b.box((-3.05, 3.05), (-2.55, 2.55), (-.5, .35), 'masonry')
    low, high = 2.4, 3.1
    for s in (-1, 1):  # one slope, higher in front
        t = [(s*3, -2.5, 0), (s*3, 2.5, 0), (s*3, 2.5, low), (s*3, -2.5, high)]
        b.quads(t if s > 0 else t[::-1], 'adobe' if s > 0 else 'brick')
    b.quads([(-3, -2.5, 2.4), (3, -2.5, 2.4), (3, -2.5, high), (-3, -2.5, high)], 'adobe')
    f = lambda y: high+(low-high)*(y+2.5)/5+.06
    xs = np.linspace(-3.4, 3.4, 9)
    for i in range(8):
        d = b.rng.normal(0, .07)
        q = [(xs[i], -3.0+d, f(-3.0)), (xs[i+1]+.05, -3.0+d, f(-3.0)), (xs[i+1]+.05, 2.9+d, f(2.9)), (xs[i], 2.9+d, f(2.9))]
        kind = 'rust_sheet' if i in (2, 5) else 'zinc'
        b.quads(q, kind)
        b.quads([tuple(np.array(p)-(0, 0, .03)) for p in q[::-1]], kind, shade=.5)
    b.rocks([(x, y, f(y), b.rng.uniform(.2, .38)) for x in (-3, -1.6, -.2, 1.3, 2.8) for y in (-2.5+b.rng.normal(0, .2), .2, 2.3)], 'rock')
    b.box((.9, 1.75), (-2.56, -2.5), (.0, 1.95), 'blue')
    b.box((.8, 1.85), (-2.6, -2.45), (1.95, 2.1), 'wood')
    window(b, -1.3, -2.5, 1.1, .9, .8)
    b.pipe([(2.3, 1.2, 2.5), (2.3, 1.2, 4.0)], .07, 'iron', 8)
    b.at(2.3, 1.2, 4.0).lathe([(.16, .02), (.01, .2)], 'iron', 10)
    b.at()
    b.box((-3.9, -3.05), (-1.8, .6), (0, 1.0), 'brick')
    b.tank(-2.2, -3.2, 0, .9, .29, 'blue', 16)
    return b


def timber_set():
    """3 m of a gallery in a small old mine, 1.8 m wide and 2.1 m high: round posts and caps, rock between them, a track and an air pipe. It has no outside. Join them along y."""
    b, n, m = Build(63), wavy(91), wavy(92)
    ring = [(-1.05, 0), (-1.12, .8), (-1.05, 1.6), (-.8, 2.25), (0, 2.4), (.8, 2.25), (1.05, 1.6), (1.12, .8), (1.05, 0)]
    fine = np.array([np.array(p)+(np.array(q)-p)*t for p, q in zip(ring, ring[1:]) for t in (0, .5)]+[ring[-1]])
    grid = []
    for y in np.linspace(-1.5, 1.5, 9):
        k = 1+.22*(n((y+1.5)/3, np.linspace(0, 1, len(fine)))-.35)
        grid.append(np.stack([fine[:, 0]*k, np.full(len(fine), y), fine[:, 1]*np.where(fine[:, 1] > 1, k, 1)], 1))
    b.sheet(np.array(grid), 'rock', smooth=False, shade=.75)
    for y in (-.9, .6):
        for s in (-1, 1):
            b.pipe([(s*.92, y, 0), (s*.78, y+.03, 2.0)], [.12, .1], 'wood', 10)
        b.pipe([(-1.0, y, 2.08), (0, y, 2.03), (1.0, y, 2.09)], .12, 'wood', 10)
    for x in np.linspace(-.8, .8, 6):
        b.box((x-.13, x+.13), (-1.4, 1.2), (2.19, 2.24), 'wood')
    b.land(np.linspace(-1.15, 1.15, 9), np.linspace(-1.5, 1.5, 9), lambda x, y: .03*m((y+1.5)/3, x/4), 'mud', shade=.8)
    for y in np.arange(-1.2, 1.5, .6):
        b.beam((-.5, y, .04), (.5, y, .04), .13, 'wood', .08)
    for x in (-.3, .3):
        b.beam((x, -1.5, .11), (x, 1.5, .11), .045, 'iron', .07)
    b.pipe([(.8, -1.5, 1.45), (.8, 1.5, 1.45)], .06, 'bare', 8, ends=False)
    b.pipe([(.86, y, 1.66+.03*cos(y*4)) for y in np.linspace(-1.5, 1.5, 7)], .02, 'dark', 5, ends=False)
    return b


def ore_cart():
    """A hand-pushed cart of 1.92 x 0.81 m for a track of 0.6 m, scraped to bare steel, with a load. It is the cart of `old-adit`."""
    b = Build(64)
    w, u = .405, .96
    b.box((-w*.7, w*.7), (-u*.85, u*.85), (.32, .42), 'iron')
    for y0, x0, y1, x1 in ((-.8, -.75, -.8, .75), (.8, .75, .8, -.75), (-.8, .75, .8, .75), (.8, -.75, -.8, -.75)):
        q = [(x0*w, y0*u, .45), (x1*w, y1*u, .45), (np.sign(x1)*w, np.sign(y1)*u, 1.12), (np.sign(x0)*w, np.sign(y0)*u, 1.12)]
        b.quads(q, 'blue')
        b.quads([(c[0]*.94, c[1]*.97, c[2]) for c in q[::-1]], 'bare')
    for s in (-1, 1):
        b.beam((s*w, -u, 1.12), (s*w, u, 1.12), .05, 'iron')
        b.beam((-w, s*u, 1.12), (w, s*u, 1.12), .05, 'iron')
        b.beam((s*w*.9, -u, .8), (s*w*.9, u, .8), .05, 'iron')
        b.rod((s*.3, u, .9), (s*.3, u+.25, 1.0), .018, 'bare', 6)
    b.rod((-.32, u+.25, 1.0), (.32, u+.25, 1.0), .02, 'bare', 6)
    m = wavy(93)
    b.land(np.linspace(-w*.9, w*.9, 9), np.linspace(-u*.93, u*.93, 15), lambda x, y: 1.0+.2*np.cos(x/w*1.4)*np.cos(y/u*1.4)+.06*m(x, y), 'ore', smooth=False)
    for y in (-.5, .5):
        b.rod((-.38, y, .17), (.38, y, .17), .03, 'iron', 8)
        for s in (-1, 1):
            b.at(s*.3, y, .17, roll=s*pi/2).lathe([(.19, -.05), (.19, -.03), (.16, -.02), (.16, .04), (.02, .05)], 'iron', 16)
            b.at().box((s*.3-.04, s*.3+.04), (y-.08, y+.08), (.15, .33), 'iron')
    return b


def stone_mill():
    """A quimbalete: a stone of a ton or two that rocks on another with a beam across, to grind ore by hand. With sacks and a basin."""
    b = Build(65)
    n = wavy(94)
    turn = np.linspace(0, 2*pi, 25)
    b.lathe([(1.25, -.1), (1.3, .22), (1.15, .42), (.95, .3), (.01, .24)], 'rock', 20)
    rows = []
    for a in np.linspace(-pi/2, pi/2, 9):
        r = .56*cos(a)**.6*(1+.18*(n(turn/(2*pi), .5+a/8)-.5))
        rows.append(np.stack([r*np.cos(turn), .8*r*np.sin(turn), .78+.5*sin(a)+0*turn], 1))
    b.at(roll=.12).sheet(rows, 'rock', smooth=False, shade=1.05)
    b.pipe([(-1.75, 0, 1.34), (0, .02, 1.3), (1.75, 0, 1.36)], .07, 'wood', 10)
    for x in (-.25, .25):
        b.pipe([(x, .42*cos(a)*1.05, .8+.56*sin(a)*1.02) for a in np.linspace(-.9, pi+.9, 11)], .025, 'dark', 5)
    b.at().lathe([(.95, .31), (.5, .33), (.01, .33)], 'murky', 20)
    for x, y, t in ((1.9, .7, .2), (2.3, .2, 1.1), (2.05, .45, 2.0)):
        z = .55 if t == 2.0 else .0
        g = []
        for h, r in ((0, .05), (.03, .26), (.25, .3), (.48, .24), (.56, .08)):
            g.append([(x+r*1.3*cos(a), y+r*.85*sin(a), z+h) for a in np.linspace(0, 2*pi, 13)])
        b.sheet(g, 'adobe', shade=1.2)
    b.rocks([(b.rng.normal(0, 1.4), 1.6+b.rng.normal(0, .3), 0, b.rng.uniform(.1, .35)) for _ in range(22)], 'ore')
    return b


def ruin():
    """A roofless house of an old camp, 9 x 6 m: round-topped mud walls on stone, one bare truss, rubble inside."""
    b, n = Build(66), wavy(95)
    def wall(p, q, holes=(), seed=.1):
        p, q = np.array(p, float), np.array(q, float)
        long = np.linalg.norm(q-p)
        way = (q-p)/long
        out = np.array([way[1], -way[0]])
        s = np.linspace(0, long, int(long*3)+1)
        top = 2.7*(.55+.75*n(s/12+seed, seed))
        for a, c, h, g in zip(s, s[1:], top, top[1:]):
            lo = 0.
            for h0, h1, z0, z1 in holes:
                if h0 <= (a+c)/2 <= h1:
                    lo = z1 if z0 == 0 else lo
                    if z0 > 0:
                        block(b, p, way, out, a, c, 0, 0, z0, z0)
                        lo = z1
            if min(h, g) > lo+.1:
                block(b, p, way, out, a, c, lo, lo, h, g)
        b.at()

    def block(b, p, way, out, a, c, z0, z1, h, g):
        t = .24
        f = lambda s, d, z: (*(p+way*s+out*d), z)
        b.quads([f(a, t, z0), f(c, t, z1), f(c, t, g), f(a, t, h)], 'adobe')
        b.quads([f(c, -t, z1), f(a, -t, z0), f(a, -t, h), f(c, -t, g)], 'adobe')
        b.quads([f(a, t, h), f(c, t, g), f(c, 0, g+.1), f(a, 0, h+.1)], 'adobe', shade=1.1)
        b.quads([f(a, 0, h+.1), f(c, 0, g+.1), f(c, -t, g), f(a, -t, h)], 'adobe', shade=1.05)
        b.quads([f(a, t, z0), f(a, t, h), f(a, -t, h), f(a, -t, z0)], 'adobe', shade=.85)
        b.quads([f(c, -t, z1), f(c, -t, g), f(c, t, g), f(c, t, z1)], 'adobe', shade=.85)
        if z0:
            b.quads([f(a, t, z0), f(a, -t, z0), f(c, -t, z1), f(c, t, z1)], 'adobe', shade=.6)
    wall((-4.5, -3), (4.5, -3), ((1.4, 2.5, .95, 1.9), (4.2, 5.3, 0, 2.05), (6.7, 7.8, .95, 1.9)), .15)
    wall((4.5, -3), (4.5, 3), ((2.4, 3.5, 1.0, 1.9),), .37)
    wall((4.5, 3), (-4.5, 3), ((5, 6, 1.0, 1.9),), .61)
    wall((-4.5, 3), (-4.5, -3), (), .83)
    wall((1.2, -2.8), (1.2, 2.8), ((1.0, 2.0, 0, 2.0),), .48)
    for x0, x1, y0, y1 in ((-4.85, 4.85, -3.35, -2.65), (-4.85, 4.85, 2.65, 3.35), (-4.85, -4.15, -3, 3), (4.15, 4.85, -3, 3)):
        b.box((x0, x1), (y0, y1), (-.4, .3), 'masonry')
    for s in (-1, 1):
        b.beam((-2, s*3, 2.5), (-2, 0, 3.6), .13, 'wood')
    b.beam((-2, -3, 2.5), (-2, 3, 2.5), .13, 'wood')
    b.beam((-4, .5, .2), (-.4, -1.6, 1.7), .12, 'wood')
    b.land(np.linspace(-4.3, 4.3, 19), np.linspace(-2.8, 2.8, 13), lambda x, y: .15+.35*n(x/9, y/9)**2, 'mud')
    b.rocks([(b.rng.uniform(-5.5, 5.5), b.rng.uniform(-4, 4), .1, b.rng.uniform(.15, .5)) for _ in range(40)], 'slope')
    b.at(-3, 1.2, .3, tip=.2, turn=.5).quads([(-1, -.5, 0), (1, -.5, 0), (1, .5, 0), (-1, .5, 0)], 'rust_sheet')
    b.quads([(-1, .5, -.01), (1, .5, -.01), (1, -.5, -.01), (-1, -.5, -.01)], 'rust_sheet')
    b.at()
    return b


def old_shed():
    """A hall of the old silver works, 24 x 17 m and 14 m high: a timber frame under rusted sheets, many of them gone. Put them in a row along x."""
    b = Build(67)
    x, y, eave, rise = 12, 8.5, 9.5, 4.2
    for q in np.linspace(-x, x, 7):
        for s in (-1, 1):
            b.beam((q, s*y, -.3), (q, s*y, eave), .3, 'wood')
            b.beam((q, s*y, eave), (q, 0, eave+rise), .26, 'wood')
            b.beam((q, s*y, 6.5), (q, s*(y-3), eave+.2), .2, 'wood')
        b.beam((q, -y, eave), (q, y, eave), .26, 'wood')
        b.beam((q, 0, eave), (q, 0, eave+rise), .2, 'wood')
    for s in (-1, 1):
        for z in (.3, 3.3, 6.4, eave):
            b.beam((-x, s*y, z), (x, s*y, z), .2, 'wood')
        for t in np.linspace(.15, .95, 5):
            b.beam((-x, s*y*(1-t), eave+rise*t), (x, s*y*(1-t), eave+rise*t), .12, 'wood')
    def skin(f, n, m, lost):
        """Sheets of 1 x 3 m on a flat side: f(u, v) for u and v from 0 to 1."""
        for i in range(n):
            for j in range(m):
                if b.rng.random() < lost*(.35+1.3*j/m):
                    continue
                d = b.rng.normal(0, .02)
                u0, u1, v0, v1 = i/n, (i+1.04)/n, j/m, (j+1.03)/m
                hang = b.rng.random() < .05
                q = [np.array(f(a, c, .18+d+(.5*(c == v0)*hang))) for a, c in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
                tone = b.rng.uniform(.8, 1.12)
                b.quads(q, 'rust_sheet', shade=tone)
                inner = [np.array(f(a, c, .165+d+(.5*(c == v0)*hang))) for a, c in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
                b.quads(inner[::-1], 'rust_sheet', shade=tone*.6)
    skin(lambda u, v, d: (-x+2*x*u, -y-d, .2+(eave-.2)*v), 24, 3, .22)
    skin(lambda u, v, d: (x-2*x*u, y+d, .2+(eave-.2)*v), 24, 3, .12)
    skin(lambda u, v, d: (-x+2*x*u, -(y+.5)*(1-v), eave-.25+(rise+.25)*v+d), 24, 3, .3)
    skin(lambda u, v, d: (x-2*x*u, (y+.5)*(1-v), eave-.25+(rise+.25)*v+d), 24, 3, .25)
    b.box((-x-.2, x+.2), (-y-.3, y+.3), (-.6, .05), 'concrete')
    return b


def chimney():
    """The chimney of the old works: riveted iron, 37 m high and 1 m wide, on a brick base, held by wires."""
    b = Build(68)
    b.box((-1.6, 1.6), (-1.6, 1.6), (-.6, .7), 'masonry')
    b.extrude([(-1.3, .7), (1.3, .7), (1.05, 5), (-1.05, 5)], -1.15, 1.15, 'brick', axis='y')
    b.box((-1.25, 1.25), (-1.25, 1.25), (5, 5.35), 'masonry')
    b.box((-.45, .45), (-1.22, -1.1), (.75, 1.9), 'dark')
    hs = np.linspace(5.35, 37, 15)
    for z, w in zip(hs, hs[1:]):
        b.lathe([(.56, z), (.5, w)], 'iron', 20, shade=b.rng.uniform(.85, 1.1))
        b.lathe([(.56, z-.06), (.6, z-.04), (.6, z+.08), (.56, z+.1)], 'iron', 20)
    b.lathe([(.5, 36.6), (.66, 36.9), (.66, 37), (.44, 37), (.44, 35)], 'iron', 20, shade=.6)
    for a in np.linspace(.4, 2*pi+.4, 5)[:-1]:
        foot = np.array([19*cos(a), 19*sin(a), .1])
        for z in (22, 33):
            b.pipe([(.55*cos(a), .55*sin(a), z), np.array([.55*cos(a), .55*sin(a), z])*.5+foot*.5-(0, 0, .9), foot], .03, 'dark', 5)
        b.box((foot[0]-.6, foot[0]+.6), (foot[1]-.6, foot[1]+.6), (-.5, .35), 'concrete')
    return b


def signs():
    """Five safety signs in a row, each on its post: danger, helmet, no entry, blasting hours and muster point. 0.8 x 0.5 m."""
    b = Build(69)
    for i, text in enumerate(('#d0a52c|#1a1815|PELIGRO|TRÁNSITO|PESADO', '#2f5f9a|#e9e4d6|USO OBLIGATORIO|DE CASCO', '#b5352c|#efe9da|PROHIBIDO|EL PASO',
                              '#d0a52c|#1a1815|TRONADURA|13:00 A 14:00|SIRENA = CORRA', '#3a7a50|#e9e4d6|PUNTO DE|ENCUENTRO')):
        x, lean = (i-2)*1.6, b.rng.normal(0, .05)
        b.at(x, 0, 0, roll=lean)
        b.beam((0, 0, -.3), (0, 0, 2.45), .06, 'steel')
        b.box((-.42, .42), (-.05, -.035), (1.88, 2.42), 'steel')
        b.board(text, (-.4, -.055, 1.9), (.4, -.055, 1.9), (-.4, -.055, 2.4))
        b.at()
        b.rocks([(x+b.rng.normal(0, .16), b.rng.normal(0, .14), 0, b.rng.uniform(.12, .26)) for _ in range(9)], 'rock')
    return b


def mine_box():
    """The hand-painted box at the turn-off from the highway: MINA and an arrow, yellow, dented and scratched. 3.6 m high."""
    b = Build(70)
    b.at(roll=.05)
    b.pipe([(0, 0, -.5), (0, 0, 3.0)], .09, 'iron', 12)
    b.at(0, 0, 2.3, turn=.12, roll=.05)
    b.box((-1.5, 1.5), (-.45, .45), (0, 1.25), 'yellow')
    b.board('#cf9f22|#1c1a17|MINA  →|VAN DER MEER SUR', (-1.48, -.46, .05), (1.48, -.46, .05), (-1.48, -.46, 1.2))
    b.board('#cf9f22|#1c1a17|←  MINA|VAN DER MEER SUR', (1.48, .46, .05), (-1.48, .46, .05), (1.48, .46, 1.2))
    for s in (-1, 1):
        a = (s*1.51, -s*.43, .05), (s*1.51, s*.43, .05), (s*1.51, -s*.43, 1.2)
        b.board('#cf9f22|#7a2a22|AGUA|SÍ|LITIO|NO', *a)
    b.at()
    b.rocks([(b.rng.normal(0, .3), b.rng.normal(0, .3), 0, b.rng.uniform(.2, .45)) for _ in range(14)], 'rock')
    return b


def mesh(b, x0, x1, y, low=.1, high=2.4):
    for x in np.arange(x0, x1+.01, .1):
        b.beam((x, y, low), (x, y, high), .008, 'steel')
    for z in np.arange(low, high+.01, .2):
        b.beam((x0, y, z), (x1, y, z), .009, 'steel')
    for z in (low, high):
        b.beam((x0, y, z), (x1, y, z), .046, 'steel')


def fence():
    """5 m of mesh fence, 2.4 m high, with barbed wire on top, a lean, and plastic bags that the wind has left."""
    b = Build(71)
    for x in (-2.5, 0, 2.5):
        b.beam((x, 0, -.3), (x, .0, 2.5), .075, 'steel')
        b.beam((x, 0, 2.5), (x, -.35, 2.85), .05, 'steel')
        b.box((x-.25, x+.25), (-.25, .25), (-.5, .08), 'concrete')
    mesh(b, -2.46, -.04, 0)
    mesh(b, .04, 2.46, 0)
    for t in (.25, .6, .95):
        b.pipe([(-2.5, -.35*t, 2.5+.35*t), (0, -.35*t, 2.47+.35*t), (2.5, -.35*t, 2.5+.35*t)], .006, 'iron', 3)
    for x, z in ((-1.7, .5), (.7, .3), (1.9, 1.2)):
        g = b.rng.uniform(.1, .22, (4, 4))
        b.sheet([[(x+(i-1.5)*.11+.03*g[i, j], -.04-g[i, j]*.6*(0 < i < 3)*(0 < j < 3), z+(j-1.5)*.1) for i in range(4)] for j in range(4)], 'white')
    return b


def gate():
    """The gate of a mine: a sliding gate of 5.2 m, a guard hut with a barrier, and the name over the road. 16 m wide."""
    b = Build(72)
    for x in (-3.2, 3.2):
        b.beam((x, 0, -.3), (x, 0, 6.2), .3, 'steel')
        b.box((x-.5, x+.5), (-.5, .5), (-.5, .3), 'concrete')
    b.beam((-3.4, 0, 6.1), (3.4, 0, 6.1), .25, 'steel')
    b.beam((-3.2, 0, 4.9), (3.2, 0, 4.9), .2, 'steel')
    b.board('#cfc8b4|#8c2a22|MINERA ESTRELLA|MINA DEL VALLE', (-3, -.16, 5.0), (3, -.16, 5.0), (-3, -.16, 6.0))
    b.box((-3, 3), (-.13, .1), (5.0, 6.0), 'steel')
    b.at(2.2, .5, .0)  # half open
    for z in (.15, 2.4):
        b.beam((-2.6, 0, z), (2.6, 0, z), .09, 'yellow')
    for x in np.linspace(-2.6, 2.6, 5):
        b.beam((x, 0, .15), (x, 0, 2.4), .08, 'yellow')
    for x in np.arange(-2.5, 2.6, .13):
        b.beam((x, 0, .15), (x, 0, 2.4), .02, 'yellow')
    b.at()
    b.box((-7.5, -4.3), (-2.2, 1.0), (-.2, .15), 'concrete')
    b.box((-7.3, -4.5), (-2.0, .8), (.15, 2.6), 'white')
    b.box((-7.7, -4.1), (-2.5, 1.2), (2.6, 2.72), 'zinc')
    b.box((-4.5, -4.46), (-1.7, .1), (1.1, 2.1), 'glass')
    window(b, -6, -2.0, 1.1, 1.6, 1.0)
    b.at(-5.9, -.6, 2.95, tip=.35).box((-1.2, 1.2), (-.6, .6), (0, .05), 'solar')
    b.at().beam((-5.9, -.1, 2.7), (-5.9, -.4, 3.0), .08, 'steel')
    b.box((-4.1, -3.7), (-2.5, -2.1), (0, 1.1), 'yellow')
    for i in range(8):
        b.at(-3.9, -2.3, 1.0, roll=-.0).box((i*.72, (i+1)*.72), (-.06, .06), (-.06, .06), 'red' if i % 2 else 'white')
    b.at()
    b.board('#d0a52c|#1a1815|ALTO|IDENTIFÍQUESE', (-7.2, -2.06, .35), (-6.0, -2.06, .35), (-7.2, -2.06, .9))
    b.at(7.2, .0, 0)
    for x in (-1.6, .9):
        b.beam((x, 0, -.3), (x, 0, 2.5), .075, 'steel')
    mesh(b, -1.56, .86, 0)
    b.at()
    return b


def penitentes():
    """A patch of old snow that the sun has cut into spikes, 8 x 8 m and about 1.35 m high, with pink dust on it."""
    b, n = Build(73), wavy(96)
    xs = np.linspace(-4, 4, 73)
    def z(x, y):
        edge = np.clip((4.1-np.hypot(x, y)*(1+.22*(n(x/16+.5, y/16+.5)-.5)))/1.2, 0, 1)
        row = abs(np.mod(y/.8+.5*n(x/8, y/8), 1)-.5)*2
        along = abs(np.mod(x/1.05+.37*np.floor(y/.8)+.6*n(y/8, x/8), 1)-.5)*2
        return 1.7*edge*(1-row)**1.1*(.35+.65*(1-along))*(.7+.6*n(x/5, y/5))+.06*edge-.02
    b.land(xs, xs, z, 'snow', shade=lambda x, y: np.clip(.55+.5*z(x, y), 0, 1.1)[..., None]*np.array([1., .95, .93]), smooth=True)
    return b


def apacheta():
    """A pile of flat stones that travellers leave at a pass, 1.5 m high, with a ribbon."""
    b = Build(74)
    rng = b.rng
    b.rocks([(r*cos(a), r*sin(a), -.03, rng.uniform(.25, .5)) for r, a in zip(rng.uniform(0, .75, 34), rng.uniform(0, 2*pi, 34))], 'rock', .6)
    z = .12
    for s in (.95, .8, .84, .66, .7, .52, .46, .5, .36, .26, .16):  # flat stones, each on the one below
        h = s*.2
        b.at(rng.normal(0, .025), rng.normal(0, .025), z, turn=rng.uniform(0, 6), tip=rng.normal(0, .04), size=(1, rng.uniform(.75, 1), 1))
        b.lathe([(.01, 0), (s*.38, 0), (s*.5, h*.45), (s*.42, h), (.01, h)], 'rock', 7, shade=rng.uniform(.85, 1.1))
        z += h*.97
    b.at()
    b.pipe([(.33*cos(a), .3*sin(a), .66+.04*sin(3*a)) for a in np.linspace(0, 2*pi, 15)], .018, 'red', 5)
    return b


def moraine():
    """Rubble that a glacier has left: blocks up to the size of a car in grey gravel, 14 x 10 m."""
    b, n = Build(75), wavy(97)
    z = lambda x, y: 1.5*np.clip(1-np.hypot(x/7, y/5)**2, 0, 1)*(.5+n(x/14, y/14))-.05
    b.land(np.linspace(-7, 7, 29), np.linspace(-5, 5, 21), z, 'rubble', shade=1.1, smooth=False)
    spots = []
    for i in range(110):
        x, y = b.rng.normal(0, 2.9), b.rng.normal(0, 2.0)
        spots.append((x, y, float(z(np.float64(x), np.float64(y)))-.15, 4.2 if i == 0 else 2.6 if i < 4 else b.rng.uniform(.3, 1.5)))
    b.rocks(spots, 'rock', .8)
    return b


def gabion():
    """A river wall of wire baskets full of round stones, 5 m long and three steps high, on a thin mat."""
    b = Build(76)
    rng = b.rng
    for k in range(3):
        y0, z0 = k*.5, k*1.
        b.box((-2.46, 2.46), (y0+.06, y0+.96), (z0+.05, z0+.94), 'rubble', shade=.7)
        spots = [(rng.uniform(-2.4, 2.4), y0+.05, z0+rng.uniform(.06, .86), rng.uniform(.17, .27)) for _ in range(85)]
        spots += [(rng.uniform(-2.4, 2.4), y0+rng.uniform(.05, .5), z0+.9, rng.uniform(.17, .27)) for _ in range(40)]
        b.rocks(spots, 'rubble', .9)
        for x in np.arange(-2.5, 2.51, .25):
            b.beam((x, y0-.06, z0), (x, y0-.06, z0+1.02), .01, 'iron')
            b.beam((x, y0-.06, z0+1.02), (x, y0+.95, z0+1.02), .01, 'iron')
        for z in np.arange(0, 1.03, .2):
            b.beam((-2.5, y0-.06, z0+z), (2.5, y0-.06, z0+z), .01, 'iron')
        for x in (-2.5, -1.25, 0, 1.25, 2.5):
            b.beam((x, y0-.07, z0), (x, y0-.07, z0+1.02), .025, 'iron')
    b.box((-2.5, 2.5), (-1.9, 1.9), (-.3, .0), 'rubble')
    return b


def strata():
    """One striped hill, 120 m long and 45 m high: maroon, cream, ochre and grey green beds that stand at 50 degrees, over a dull foot."""
    b, n, m = Build(77), wavy(98), wavy(99)
    xs, ys = np.linspace(-60, 60, 121), np.linspace(-40, 40, 81)
    def high(x, y):
        ridge = 45*np.clip(np.cos(x/60*pi/2), 0, 1)**.7*(.8+.35*n(x/120, .2))
        slope = np.clip(1-abs(y+3*np.sin(x/17))/40, 0, 1)
        gully = (abs(np.mod(x/13+.5*n(x/60, y/80), 1)-.5)*2)*5*slope*(1-slope)*3
        return ridge*slope**1.15-gully*(ridge > 4)*.7+.6*(m(x/30, y/30)-.5)*slope
    beds = np.array([rgb(c)/rgb('#a19891') for c in ('#7a5450', '#b0a594', '#6f7568', '#94705a', '#c2a882', '#6a4a4a', '#a18389', '#8c8f7e', '#b98a72', '#bdb2a0', '#74504a')])
    edges = np.cumsum(b.rng.uniform(2, 9, 60))-60
    def tone(x, y):
        z = high(x, y)
        cut = x*.75+z*.65+1.4*(n(x/40, y/40)-.5)
        bed = np.searchsorted(edges, cut) % len(beds)
        dull = np.clip(1-z/12, 0, .85)[..., None]
        return beds[bed]**1.9*(1-dull)+np.array([1.02, .93, .82])*dull
    b.land(xs, ys, high, 'strata', shade=tone)
    return b


def salt_crust():
    """A tile of 12 x 12 m of a salt flat: cells of 1 to 2 m with low white ridges, all a little different."""
    b = Build(78)
    from scipy.spatial import cKDTree
    p = b.rng.uniform(-6, 6, (72, 2))
    far = np.concatenate([p+(i*12, j*12) for i in (-1, 0, 1) for j in (-1, 0, 1)])
    tree, n = cKDTree(far), wavy(100)
    def z(x, y):
        d, _ = tree.query(np.stack([x, y], -1), k=2)
        edge = (d[..., 1]-d[..., 0])
        return .11*np.exp(-(edge/.11)**2)*(.5+n(x/12, y/12))+.012*(n(x/3, y/3)-.5)
    grid = np.linspace(-6, 6, 109)
    b.land(grid, grid, z, 'salt', shade=lambda x, y: np.clip(.93+1.6*z(x, y), 0, 1.15))
    return b


PIECES = {'company-block': company_block, 'outdoor-stair': outdoor_stair, 'high-town-house': high_house, 'timber-gallery': timber_set, 'ore-cart': ore_cart, 'stone-mill': stone_mill,
          'roofless-house': ruin, 'old-works-shed': old_shed, 'iron-chimney': chimney, 'safety-signs': signs, 'mina-box-sign': mine_box, 'mesh-fence': fence, 'mine-gate': gate,
          'penitentes': penitentes, 'apacheta': apacheta, 'moraine-boulders': moraine, 'gabion-wall': gabion, 'striped-hill': strata, 'salt-crust': salt_crust}
