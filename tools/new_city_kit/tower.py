"""Towers of the Financial District: a white wave that runs round every floor, glass behind it, and a line of cool light.

Modules are 3 m wide. A floor is 4 m high, a lobby and a sky garden 8 m. Walls have their origin at the bottom middle of the wall line, as in the old kit.
Corners are quarter circles of 3 m radius in a tile of 3 x 3 m, with the origin in the middle of the tile.
"""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, DUST, M, Build, blend, noise, plain, rgb, solid, step, tint
from solid import unit


def panels(seed, colour='#dcdcd6'):
    """White composite with fine seams, clean but for a little dust below each seam."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        line = 1-step(np.minimum(np.mod(x*2, 1), 1-np.mod(x*2, 1)), .002, .005)
        streak, cloud = noise(rng, 1024, 1., 4, 200, 1, 12), noise(rng, 1024, 1.5, 1, 20)
        out = tint(np.broadcast_to(rgb(colour), (1024, 1024, 3)), (.96+.06*cloud)*(1-.35*line))
        return blend(out, DUST, .22*step(streak, .6, 1)), .5-.5*line
    return make


def pane(seed, colour='#5b7c86'):
    """Dark glass that mirrors the sky, each pane with its own tone."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:512, :512]/512
        tone = rng.uniform(.75, 1.2, (4, 4))[np.floor(y*4).astype(int), np.floor(x*4).astype(int)]
        return tint(np.broadcast_to(rgb(colour), (512, 512, 3)), tone), .5+.0*y
    return make


def hologram(seed):
    """Cloth whose colour runs from violet over rose to cyan."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:512, :512]/512
        t = np.mod(y+.12*np.sin(2*pi*x)+.15*noise(rng, 512, 1.5, 1, 8), 1)
        stops = [rgb(c) for c in ('#6a4fc0', '#d0569c', '#f0a07a', '#58c6c8', '#6a4fc0')]
        out = np.stack([np.interp(t, np.linspace(0, 1, 5), [s[i] for s in stops]) for i in range(3)], -1)
        return tint(out, .85+.15*np.sin(y*2*pi*64)), .0*y
    return make


solid.MATERIALS.update(shell=(panels(200), 6, .35, 0), pane=(pane(201), 6, .06, .85), pale_wood=(plain(202, '#c9ab82', .25, .15), 1.5, .7, 0), pale_stone=(plain(203, '#c4c0b6', .12, .1), 3, .75, 0),
                       cool=(plain(204, '#dff4ff', 0), 1, .3, 0), lit_pane=(pane(205, '#8d8672'), 6, .08, .7), office=(pane(211, '#7f8a86'), 6, .1, .5), floor_light=(plain(212, '#dff4ff', 0), 1, .3, 0), leaf_a=(plain(206, '#55702f', .4), .5, .8, 0), leaf_b=(plain(207, '#7a9a4a', .4), .5, .8, 0),
                       soil=(plain(208, '#4a3a2c', .4, .5), 1, .98, 0), hologram=(hologram(209), 4, .5, 0), chrome=(plain(210, '#b9bcbd', .05), 2, .18, .9))
solid.GLOW.update(cool=(3.2, 4.2, 5.0), lit_pane=(1.0, .72, .42), office=(.95, .9, .75), floor_light=(1.0, 1.35, 1.6), hologram=(.9, .9, .9))
solid.SHINES.update(('lit_pane', 'office', 'hologram'))


def straight(u, out, z):
    u, out, z = np.broadcast_arrays(*(np.asarray(q, float) for q in (u, out, z)))
    return np.stack([-M/2+M*u, -out, z], -1)


def bent(u, out, z):
    u, out, z = np.broadcast_arrays(*(np.asarray(q, float) for q in (u, out, z)))
    t = -pi/2+u*pi/2
    return np.stack([-M/2+(M+out)*np.cos(t), M/2+(M+out)*np.sin(t), z], -1)


def waves(place):
    return 1 if place is straight else 2


def sweep(b, place, outline, kind, count=12, smooth=True, shade=1., u0=0., u1=1.):
    """Draw a profile along the wall. A point of it is (distance in front of the wall, how much it takes part in the wave, height)."""
    u = np.linspace(u0, u1, count*waves(place)+1)
    wave = np.cos(2*pi*waves(place)*u)
    b.sheet([place(u, o+w*wave, z) for o, w, z in outline], kind, smooth=smooth, shade=shade)


def band(b, place, z=0., big=1.):
    """The white wave of a floor, with its line of light."""
    k = big
    sweep(b, place, [(.0, 0, z), (.18*k, .09*k, z+.02), (.31*k, .17*k, z+.1), (.36*k, .2*k, z+.3)], 'shell')
    sweep(b, place, [(.36*k, .2*k, z+.3), (.355*k, .2*k, z+.345)], 'cool')
    sweep(b, place, [(.355*k, .2*k, z+.345), (.33*k, .18*k, z+.52), (.22*k, .11*k, z+.66), (.0, 0, z+.72)], 'shell')


def glass(b, place, z0, z1, out=0., bars=2, kind='pane'):
    sweep(b, place, [(out, 0, z0), (out, 0, z1)], kind, 6 if place is bent else 1)
    for u in np.linspace(0, 1, bars*waves(place)+1)[:-1]:
        p, q = place(u, out+.03, z0), place(u, out+.03, z1)
        b.beam(p, q, .05, 'chrome')


def leaves(b, spots, n, size, spread=.3, hang=0.):
    """Small leaves as thin diamonds round some points. Some hang down in strings."""
    rng = b.rng
    n = int(n/(1, 2.2, 5)[b.level])
    grow = (1, 1.4, 2.0)[b.level]
    spots = np.asarray(spots, float)
    for kind in ('leaf_a', 'leaf_b'):
        at = spots[rng.integers(len(spots), size=n//2)]+rng.normal(0, spread, (n//2, 3))*(1, 1, .7)
        at[:, 2] -= hang*rng.uniform(0, 1, n//2)**2
        way, face = unit(rng.normal(size=(n//2, 3))+(0, 0, .5-hang)), unit(rng.normal(size=(n//2, 3))+(0, -.6, .8))
        side = unit(np.cross(way, face))
        s = size*grow*rng.uniform(.7, 1.3, (n//2, 1))
        q = np.stack([at-way*s*.5, at+side*s*.22, at+way*s*.5, at-side*s*.22], 1)
        shade = np.repeat(rng.uniform(.65, 1.15, n//2), 1)
        for w in (q, q[:, ::-1]):
            b.add(np.concatenate([w[:, [0, 1, 2]], w[:, [0, 2, 3]]]), kind, normals=np.repeat(np.concatenate([np.tile(unit(face+(0, -.3, .8)), (1, 1))]*2)[:, None], 3, 1), shade=np.r_[shade, shade])


def floor(place, kind='pane'):
    def make():
        """One floor of a tower: glass behind a white wave with a line of light. In the lit version somebody still works."""
        b = Build(210)
        band(b, place)
        glass(b, place, .7, 4.0, kind=kind)
        return b
    return make


def fins():
    """A floor with upright fins of pale wood that turn a little from one to the next, so a whole front seems to move."""
    b = Build(211)
    band(b, straight, 0, .7)
    glass(b, straight, .5, 4.0, 0, 1)
    for i in range(6):
        u = (i+.5)/6
        b.at(-1.5+3*u, -.34, 0, turn=.75*sin(2*pi*u)).box((-.035, .035), (-.28, .28), (.02, 4.02), 'pale_wood')
    b.at()
    return b


def garden():
    """A floor with a terrace: the wave swells to a deep planter full of green that hangs over its edge."""
    b = Build(212)
    sweep(b, straight, [(0, 0, 0), (.5, .1, .0), (1.25, .2, .12), (1.45, .25, .45)], 'shell')
    sweep(b, straight, [(1.45, .25, .45), (1.45, .25, .5)], 'cool')
    sweep(b, straight, [(1.45, .25, .5), (1.42, .25, .95), (1.3, .25, 1.0), (1.26, .25, .8)], 'shell')
    sweep(b, straight, [(1.26, .25, .8), (.6, .1, .8)], 'soil')
    sweep(b, straight, [(.6, .1, .8), (.6, .1, .95), (.5, .1, .95), (.5, .1, .3)], 'shell')
    sweep(b, straight, [(.5, .1, .3), (0, 0, .3)], 'pale_stone')
    glass(b, straight, .3, 4.0)
    u = np.linspace(.04, .96, 9)
    leaves(b, [straight(q, 1.0+.2*cos(2*pi*q), 1.1) for q in u], 300, .26, .2)
    leaves(b, [straight(q, 1.48+.25*cos(2*pi*q), .85) for q in u], 190, .2, .07, 1.2)
    return b


def blank():
    """A closed floor for the side where lifts and shafts are: white panels and a grille."""
    b = Build(213)
    band(b, straight, 0, .35)
    sweep(b, straight, [(.02, 0, .4), (.02, 0, 4.0)], 'shell', 1)
    for z in np.linspace(3.1, 3.7, 7):
        b.box((-.9, .9), (-.06, -.02), (z, z+.05), 'chrome')
    return b


def lobby(place):
    def make():
        """The lobby, 8 m high: clear glass with a warm room behind, slim white columns like bones, and a deep white edge above."""
        b = Build(214)
        sweep(b, place, [(.5, 0, -.1), (.5, 0, .3), (-.3, 0, .3)], 'pale_stone', 4, smooth=False)
        glass(b, place, .3, 7.0, -.25, 1, 'lit_pane')
        sweep(b, place, [(-.3, 0, 7.0), (.5, .1, 7.05), (.95, .25, 7.3), (1.05, .3, 7.6)], 'shell')
        sweep(b, place, [(1.05, .3, 7.6), (1.04, .3, 7.66)], 'cool')
        sweep(b, place, [(1.04, .3, 7.66), (.8, .22, 7.9), (.0, 0, 8.0)], 'shell')
        for i in range(waves(place)):
            u = (i+.5)/waves(place)
            foot, knee, head = place(u, .15, .28), place(u, .0, 3.4), place(u, .35, 7.12)
            path = [foot, place(u, .05, 1.6), knee, place(u, .1, 5.4), head]
            b.pipe(path, [.2, .13, .1, .14, .34], 'shell', 14)
        return b
    return make


def entrance():
    """The entrance of a tower, two modules wide and 8 m high: a round glass door under a white tongue that reaches 4 m over the plaza."""
    b = Build(215)
    b.box((-3, 3), (-.5, .3), (-.1, .3), 'pale_stone')
    for s in (-1, 1):
        b.quads([(s*3, .25, .3), (s*1.6, .25, .3), (s*1.6, .25, 7), (s*3, .25, 7)][::-s], 'pane')
        b.beam((s*1.6, .2, .3), (s*1.6, .2, 7), .1, 'chrome')
    b.box((-1.6, 1.6), (.22, .3), (3.5, 7), 'pane')
    b.at(0, .2, .3).lathe([(1.5, 0), (1.5, 2.9)], 'lit_pane', 28)
    b.lathe([(1.58, 2.9), (1.62, 3.0), (1.62, 3.3), (1.4, 3.4), (.01, 3.4)], 'shell', 28)
    b.lathe([(1.625, 3.1), (1.625, 3.16)], 'cool', 28)
    b.at()
    for a in (-.9, -.3, .3, .9):
        b.beam((1.52*sin(a), .2-1.52*cos(a), .3), (1.52*sin(a), .2-1.52*cos(a), 3.2), .05, 'chrome')
    xs = np.linspace(-1, 1, 17)
    rows_top, rows_low = [], []
    for v in np.linspace(0, 1, 11):
        half = 3*(1-.55*v**2.2)
        y = .1-4.6*v
        rise = 5.0+.9*v**1.6
        rows_low.append([(x*half, y, rise+.55*x*x*(1-.5*v)) for x in xs])
        rows_top.append([(x*half, y, rise+.34*(1-v*.8)+.55*x*x*(1-.5*v)) for x in xs])
    b.sheet(rows_low, 'shell')
    b.sheet(rows_top[::-1], 'shell')
    low, top = np.array(rows_low), np.array(rows_top)
    b.sheet([low[-1], top[-1]], 'shell')
    b.sheet([low[::-1, 0], top[::-1, 0]], 'shell')
    b.sheet([low[:, -1], top[:, -1]], 'shell')
    edge = np.concatenate([low[:, 0], low[-1, 1:-1], low[::-1, -1]])+(0, 0, -.015)
    b.pipe(edge, .025, 'cool', 6, ends=False)
    b.box((-3, 3), (-.9, .2), (7.05, 8.0), 'shell')
    b.box((-3, 3), (-.92, -.9), (7.6, 7.66), 'cool')
    b.board('#dcdcd6|#3a4146|CENTRO MUNDIAL DE COMERCIO', (-2.6, -.915, 7.14), (2.6, -.915, 7.14), (-2.6, -.915, 7.52))
    return b


def boutique():
    """A shop of the podium, 8 m high: a window that swells out like a drop, one thing on show, and white louvres above."""
    b = Build(216)
    b.box((-1.5, 1.5), (-.5, .3), (-.1, .3), 'pale_stone')
    u = np.linspace(.06, .94, 17)
    swell = lambda q: .95*np.sin(pi*(q-.06)/.88)**.8
    b.sheet([straight(u, swell(u)*k+.0, z) for z, k in ((.5, .8), (1.3, 1), (2.6, 1), (3.5, .8))], 'lit_pane')
    for (z0, k0), (z1, k1) in (((.3, .6), (.5, .8)), ((3.5, .8), (3.8, .55))):
        b.sheet([straight(u, swell(u)*k0+.06, z0), straight(u, swell(u)*k1+.06, z1)], 'shell')
    b.sheet([straight(u, .0*u, .3), straight(u, swell(u)*.6+.06, .3)][::-1], 'shell')
    b.sheet([straight(u, swell(u)*.55+.06, 3.8), straight(u, .0*u, 3.95)], 'shell')
    b.pipe(straight(u, swell(u)*.82+.07, 3.52), .022, 'cool', 6)
    for x in (-1.41, 1.41):
        b.box((x-.09, x+.09), (-.12, .2), (.3, 4.0), 'shell')
    b.box((-1.5, 1.5), (0, .05), (3.9, 7.1), 'dark')
    for z in np.linspace(4.05, 6.9, 15):
        b.at(0, -.16, z, tip=.45).box((-1.5, 1.5), (-.14, .14), (-.015, .015), 'shell')
    b.at()
    sweep(b, straight, [(.0, 0, 7.0), (.5, .1, 7.05), (.95, .25, 7.3), (1.05, .3, 7.6)], 'shell')
    sweep(b, straight, [(1.05, .3, 7.6), (1.04, .3, 7.66)], 'cool')
    sweep(b, straight, [(1.04, .3, 7.66), (.8, .22, 7.9), (.0, 0, 8.0)], 'shell')
    b.board('#dcdcd6|#3a4146|AURA', (-.6, -.7, 3.62), (.6, -.7, 3.62), (-.6, -.64, 3.8))
    return b


def sky_garden(place):
    def make():
        """An open floor, 8 m high, in the middle of a tower: trees and ferns behind a glass rail, white columns, and a lit ceiling."""
        b = Build(217)
        band(b, place, 0, 1.6)
        sweep(b, place, [(.1, 0, .72), (-2.4, 0, .72)], 'pale_stone', 4)
        sweep(b, place, [(-2.4, 0, .72), (-2.4, 0, 8.0)], 'leaf_a', 4, shade=.55)
        sweep(b, place, [(-2.4, 0, 7.9), (.1, 0, 7.9)], 'shell', 4, shade=.9)
        sweep(b, place, [(-1.5, 0, 7.88), (-1.3, 0, 7.88)], 'cool', 4)
        sweep(b, place, [(.06, 0, .72), (.06, 0, 1.75)], 'pane', 4)
        u = np.linspace(0, 1, 9)
        b.pipe(place(u, .06, 1.78), .035, 'chrome', 6, ends=False)
        for i in range(waves(place)):
            w = (i+.5)/waves(place)
            b.pipe([place(w, -.45, .7), place(w, -.5, 3), place(w, -.5, 5.6)], [.2, .14, .13], 'shell', 12)
            for d in (-.3/waves(place), 0, .3/waves(place)):
                b.pipe([place(w, -.5, 5.5), place(w+d*.5, -.45, 6.8), place(w+d, -.3, 7.95)], [.11, .08, .1], 'shell', 8)
        sweep(b, place, [(-.7, 0, .72), (-.7, 0, 1.15), (-.8, 0, 1.15), (-.85, 0, 1.0)], 'shell', 4)
        sweep(b, place, [(-.85, 0, 1.05), (-2.4, 0, 1.05)], 'soil', 4)
        count = 1.3 if place is bent else 1
        leaves(b, [place(q, d, 1.35) for q in np.linspace(.06, .94, 7) for d in (-1, -1.5)], int(260*count), .3, .24)
        tip = place(.3, -1.5, 4.6)
        b.pipe([place(.3, -1.5, 1.0), place(.33, -1.45, 2.8), tip], [.07, .05, .03], 'pale_wood', 7)
        leaves(b, tip+b.rng.normal(0, .42, (9, 3)), int(260*count), .3, .28)
        return b
    return make


def crown(place):
    def make():
        """The top of a tower: petals of solar glass that lean out, 6 m high, with light along their edges."""
        b = Build(218)
        band(b, place, 0, 1.2)
        n = 2*waves(place)
        for i in range(n):
            a, c = (i+.03)/n, (i+.97)/n
            rows, inner = [], []
            for v in np.linspace(0, 1, 7):
                shut = .5*v**3
                u = np.linspace(a+(c-a)*.5*shut, c-(c-a)*.5*shut, 5)
                z = .6+5.4*v*(1-.1*abs(np.linspace(-1, 1, 5))**2*v)
                rows.append(place(u, .15+.5*v+1.1*v**2, z))
                inner.append(place(u, .1+.5*v+1.1*v**2, z+.02))
            g = np.array(rows)
            b.sheet(g, 'solar')
            b.sheet(np.array(inner)[:, ::-1], 'shell')
            b.pipe(np.concatenate([g[:, 0], g[-1, 1:-1], g[::-1, -1]]), .028, 'cool' if i % 2 == 0 else 'shell', 6, ends=False)
        sweep(b, place, [(.05, 0, .7), (-.2, 0, .7)], 'shell', 4)
        return b
    return make


def roof():
    """A piece of tower roof, 3 x 3 m, with a path and low green."""
    b = Build(219)
    b.box((-1.5, 1.5), (-1.5, 1.5), (-.2, 0), 'pale_stone')
    b.box((-1.5, 1.5), (-1.5, .6), (0, .1), 'soil')
    b.box((-1.5, 1.5), (.56, .62), (0, .14), 'shell')
    leaves(b, [(x, y, .16) for x in np.linspace(-1.3, 1.3, 6) for y in np.linspace(-1.3, .4, 4)], 220, .2, .16)
    return b


def roof_corner():
    """The quarter circle of roof that closes a round corner."""
    b = Build(220)
    t = np.linspace(-pi/2, 0, 13)
    c = np.array([-1.5, 1.5])
    ring = [(c[0]+3*cos(a), c[1]+3*sin(a)) for a in t]
    b.extrude([tuple(c), *ring], -.2, 0, 'pale_stone', axis='z')
    return b


def drone_pad():
    """A landing pad for delivery drones, 6 x 6 m, for a roof: a white disc on legs with a ring of light, a number and a parcel locker."""
    b = Build(221)
    b.at(0, 0, 0).lathe([(.01, .75), (1.2, .75), (2.6, .95), (2.85, 1.1), (2.8, 1.2), (.01, 1.2)], 'shell', 40)
    b.lathe([(2.35, 1.202), (2.25, 1.203)], 'cool', 40)
    for a in np.linspace(0, 2*pi, 7)[:-1]:
        b.beam((1.1*cos(a), 1.1*sin(a), 0), (1.9*cos(a), 1.9*sin(a), .95), .12, 'chrome')
    b.board('#dcdcd6|#3a4146|D4', (-.9, -.6, 1.206), (.9, -.6, 1.206), (-.9, .6, 1.206))
    b.box((1.9, 2.9), (2.2, 2.9), (0, 1.9), 'shell')
    for i in range(3):
        for j in range(4):
            b.box((1.95+i*.31, 2.22+i*.31), (2.17, 2.2), (.15+j*.43, .53+j*.43), 'chrome')
    b.at(-2.5, 2.5, 0).lathe([(.05, 0), (.03, 3)], 'shell', 10)
    b.lathe([(.06, 3), (.06, 3.2), (.01, 3.22)], 'green_lamp', 10)
    b.at()
    # A drone that has just landed.
    b.at(.9, 1.0, 1.2, turn=.5)
    b.box((-.25, .25), (-.35, .35), (.16, .34), 'shell')
    b.box((-.18, .18), (-.22, .22), (0, .16), 'pale_wood')
    for x in (-1, 1):
        for y in (-1, 1):
            b.beam((x*.2, y*.25, .3), (x*.62, y*.62, .36), .05, 'rubber')
    for x in (-1, 1):
        for y in (-1, 1):
            s, c = sin(.5), cos(.5)
            b.at(.9+x*.62*c-y*.62*s, 1.0+x*.62*s+y*.62*c, 1.56).lathe([(.3, 0), (.34, 0), (.34, .05), (.3, .05), (.3, 0)], 'rubber', 16)
    b.at()
    return b


DECK = 8.0


def walkway():
    """6 m of a raised walkway between towers, with its floor at 8 m: white ribs, glass on both sides, and light in the floor."""
    b = Build(222)
    ring = lambda a, k=1.: (2.0*k*sin(a), DECK+1.45-1.75*k*cos(a))
    def strip(a0, a1, kind, n, k=1., flip=False):
        a = np.linspace(a0, a1, n)
        rows = [[(x, *ring(q, k)) for x in np.linspace(3, -3, 5)] for q in a]
        b.sheet(rows if not flip else [r[::-1] for r in rows], kind)
    strip(-.8, .8, 'shell', 9)
    strip(.8, 2.35, 'pane', 9)
    strip(2.35, 2*pi-2.35, 'shell', 9)
    strip(2*pi-2.35, 2*pi-.8, 'pane', 9)
    for x in np.linspace(-3, 1.5, 4):
        b.pipe([(x, *ring(q, 1.02)) for q in np.linspace(0, 2*pi, 25)], .07, 'shell', 8, ends=False)
    b.box((-3, 3), (-1.25, 1.25), (DECK-.02, DECK), 'pale_stone')
    for s in (-1, 1):
        y, z = ring(s*.8, 1.005)
        b.box((-3, 3), sorted((y, y+s*.04)), (z-.02, z+.03), 'cool')
    return b


def walkway_leg():
    """A white leg for the walkway that opens like a hand, 7.7 m high. Put one every 12 or 18 m."""
    b = Build(223)
    b.at().lathe([(.9, -.1), (.75, .1), (.45, .5), (.3, 1.4)], 'shell', 24)
    b.pipe([(0, 0, 1.3), (0, 0, 4.2)], [.3, .26], 'shell', 18)
    for s in (-1, 1):
        for x in (-1, 1):
            b.pipe([(0, 0, 4.0), (x*.25, s*.35, 5.2), (x*1.1, s*1.0, 6.9), (x*1.5, s*1.25, 8.1)], [.24, .17, .12, .1], 'shell', 12)
    b.lathe([(.46, .5), (.44, .55)], 'cool', 24)
    return b


PIECES = {'tower-lobby': lobby(straight), 'tower-lobby-corner': lobby(bent), 'tower-entrance': entrance, 'tower-boutique': boutique, 'tower-wall': floor(straight), 'tower-wall-lit': floor(straight, 'office'), 'tower-wall-fins': fins,
          'tower-wall-garden': garden, 'tower-wall-blank': blank, 'tower-corner': floor(bent), 'sky-garden': sky_garden(straight), 'sky-garden-corner': sky_garden(bent),
          'tower-crown': crown(straight), 'tower-crown-corner': crown(bent), 'tower-roof': roof, 'tower-roof-corner': roof_corner, 'drone-pad': drone_pad, 'raised-walkway': walkway, 'walkway-leg': walkway_leg}
COARSE.update({n: .8 for n in PIECES})
