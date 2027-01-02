"""What the pieces of the old squares share: thick walls with deep openings, roofs that sag, and plaster that falls off mud brick.

It uses the toolbox of the mining kit and the materials of the new city. z is up, and the front of a piece looks to -y.
"""
from contextlib import contextmanager
from math import cos, pi, sin
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'new_city_kit'))
from base import COARSE, CURB, Build, blend, noise, painted, plain, rail, rgb, run, solid, step, tint, wavy  # noqa: E402,F401
import living  # noqa: E402,F401  for its materials
import market  # noqa: E402,F401
import crossings  # noqa: E402,F401
from solid import unit  # noqa: E402
from tower import leaves  # noqa: E402,F401

COARSE.clear()


def plaster(seed, colour, fallen=.06, under='mud', dust=.16):
    """Many coats of lime paint on mud brick. `fallen` is how much of it is gone."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        cloud, fine, grain = noise(rng, 1024, 1.5, 1, 30), noise(rng, 1024, 1.1, 8, 300), noise(rng, 1024, .4, 60, 500)
        streak = noise(rng, 1024, 1., 5, 200, 1, 14)
        coat = tint(np.broadcast_to(rgb(colour), (1024, 1024, 3)), .84+.2*cloud+.07*fine)
        coat = tint(coat, 1-.3*step(streak, .72, 1))
        older = noise(rng, 1024, 1.3, 3, 120)
        coat = blend(coat, rgb(('#c9bfa8', '#8fa6ae', '#b98b6c')[seed % 3]), .75*step(older, .9, .915))
        crack = 1-step(abs(noise(rng, 1024, 1.7, 2, 120)-.5), .0008, .004)
        coat = tint(coat, 1-.35*crack)
        rows, cols = 24, 8
        r = np.floor(y*rows).astype(int)
        u = np.mod(x*cols+(r % 2)*.5+rng.uniform(-.1, .1, rows)[r], cols)
        edge = np.minimum(np.minimum(np.mod(u, 1), 1-np.mod(u, 1))/cols, np.minimum(np.mod(y*rows, 1), 1-np.mod(y*rows, 1))/rows)+.004*(fine-.5)
        brick = step(edge, .001, .007)
        tone = rng.uniform(.82, 1.12, (rows, cols))[r, np.floor(u).astype(int)]
        low, high = {'mud': ('#6f5439', '#a98a63'), 'brick': ('#85503c', '#ab7055')}[under]
        mud = tint(blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .25+.75*brick), tone*(.8+.35*grain))
        where = .78*noise(rng, 1024, 1.5, 2, 60)+.22*fine
        cut = np.quantile(where, 1-fallen)
        gone = step(where, cut, cut+.006)
        rim = step(where, cut-.02, cut)*(1-gone)
        out = blend(blend(coat, rgb('#d2c8b4'), .6*rim), mud, gone)
        out = tint(out, 1-.35*gone*(1-step(where, cut, cut+.03)))
        return blend(out, DUST, dust*noise(rng, 1024, 1.3, 1, 40)), .55-.4*gone+.1*grain-.1*crack+.12*brick*gone
    return make


DUST = solid.DUST


def clay(seed, low='#594b44', high='#8c6453', new=.1):
    """Half round tiles in rows, old ones grey with lichen, and red ones where the roof was mended."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        cols, rows = 20, 16
        c = np.floor(x*cols).astype(int)
        v = y*rows+rng.uniform(-.25, .25, cols)[c]
        r = np.mod(np.floor(v).astype(int), rows)
        wave = np.sin(np.mod(x*cols, 1)*pi)
        end = 1-step(np.mod(v, 1), .02, .14)
        tone = rng.uniform(0, 1, (rows, cols))[r, c]
        mended = (ndimage_blur(rng.random((rows, cols))) > np.quantile(ndimage_blur(np.random.default_rng(seed).random((rows, cols))), 1-new))[r, c]
        colour = blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .75*tone+.25*noise(rng, 1024, 1.3, 2, 60))
        colour = blend(colour, tint(rgb('#a95c40'), .85+.3*tone), .85*mended)
        colour = blend(colour, rgb('#8f9184'), .55*step(noise(rng, 1024, 1.1, 6, 200), .72, .86)*(1-mended))
        return tint(colour, (.45+.65*wave)*(1-.4*end)*(.9+.2*noise(rng, 1024, .5, 30, 500))), .9*wave-.3*end
    return make


def ndimage_blur(a):
    return solid.ndimage.gaussian_filter(a, 1.1, mode='wrap')


def cobbles(seed, low, high, n=900, soil='#6f6250'):
    """Round river stones on edge in earth."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        k = int(n**.5)
        which, d, e, off = solid.cells(rng, k*k)
        dome = step((e-d)*k, .04, .55)
        tone = rng.uniform(0, 1, k*k)[which]
        grain = noise(rng, 1024, .6, 20, 500)
        stone = tint(blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), tone), (.68+.42*dome)*(.9+.2*grain))
        ground = tint(np.broadcast_to(rgb(soil), (1024, 1024, 3)), .75+.4*grain)
        out = blend(ground, stone, step(dome, .08, .3))
        weed = step(noise(rng, 1024, 1.3, 2, 60), .72, .85)*(1-step(dome, .05, .25))
        return blend(out, rgb('#6a7342'), .7*weed), .9*dome+.06*grain
    return make


def cement_tiles(seed, a, b, count=8):
    """Pressed cement tiles in two colours, like a board of chess, worn where people walk."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        i, j = np.floor(x*count).astype(int), np.floor(y*count).astype(int)
        odd = (i+j) % 2
        u, v = np.mod(x*count, 1), np.mod(y*count, 1)
        edge = np.minimum(np.minimum(u, 1-u), np.minimum(v, 1-v))
        spot = 1-step(abs(u-.5)+abs(v-.5), .18, .21)
        colour = blend(np.broadcast_to(rgb(a), (1024, 1024, 3)), rgb(b), np.where(spot > 0, 1-odd, odd)*1.)
        colour = tint(colour, rng.uniform(.88, 1.06, (count, count))[j, i])
        gap = 1-step(edge, .01, .035)
        crack = (1-step(abs(noise(rng, 1024, 1.7, 2, 120)-.5), .001, .005))
        colour = blend(colour, rgb('#b3a797'), .45*noise(rng, 1024, 1.4, 1, 40))
        return blend(colour, rgb('#5f564b'), np.maximum(.7*gap, .5*crack)), .5-.4*gap
    return make


def planks(seed, colour, count=8, bare=.2):
    """Old painted boards that run up, grey where the paint is gone."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        gap = 1-step(np.minimum(np.mod(x*count, 1), 1-np.mod(x*count, 1)), .02, .06)
        tone = rng.uniform(.86, 1.1, count)[np.floor(x*count).astype(int)]
        grain, wear = noise(rng, 1024, .9, 6, 400, 14, 1), noise(rng, 1024, 1.1, 4, 200, 1, 9)
        grey = tint(rgb('#857d72')*np.ones((1024, 1024, 3)), .7+.5*grain)
        cut = np.quantile(wear, 1-bare)
        out = blend(tint(np.broadcast_to(rgb(colour), (1024, 1024, 3)), .85+.2*grain), grey, step(wear, cut, cut+.05))
        return tint(out, tone*(1-.65*gap)), .5-.5*gap+.15*grain
    return make


WALLS = dict(lime=('#d3cdbf', .05), ochre=('#c79a4b', .05), sky=('#7c9fb5', .05), mint=('#8fae9c', .05), rose=('#c08878', .06), clay_red=('#a9573f', .05), sand=('#c8b48e', .05), teal_wall=('#4f8d8b', .05))
BANDS = dict(band_blue=('#274a78', .2), band_red=('#7c3429', .2), band_green=('#3f6a52', .22), band_grey=('#77736b', .2), band_ochre=('#a2712e', .2), band_lime=('#b9b1a0', .3))
for i, (k, (c, f)) in enumerate({**WALLS, **BANDS}.items()):
    solid.MATERIALS[k] = (plaster(900+i, c, f), 5 if k in WALLS else 3.4, .95, 0)
solid.MATERIALS.update(
    mud_wall=(plaster(920, '#b7a07c', .55), 4, .97, 0), old_lime=(plaster(921, '#cdc6b6', .18), 4.5, .96, 0), tile_roof=(clay(925), 4.8, .95, 0), tile_new=(clay(926, '#8a5040', '#b26a4c', .5), 4.8, .9, 0),
    cobble=(cobbles(930, '#8b7f6c', '#bcab8c'), 3, .9, 0), pebble=(cobbles(931, '#6f6a60', '#a69c8a', 1600, '#827a6b'), 2, .92, 0), slab=(solid.masonry(932, '#857a6c', '#a59a88', 4, 3, False), 3, .93, 0),
    chess_pink=(cement_tiles(933, '#b98c84', '#cbb08c'), 1.6, .8, 0), chess_red=(cement_tiles(934, '#8f4a3c', '#bda98c'), 1.6, .8, 0), stone_cut=(solid.masonry(935, '#8f7f6e', '#b5a590', 6, 3, False), 3, .95, 0), red_stone=(solid.masonry(936, '#7d5a4b', '#a57d68', 7, 4), 2.6, .96, 0),
    door_green=(planks(940, '#2f5f48'), 1.2, .8, 0), door_blue=(planks(941, '#2b5688'), 1.2, .8, 0), door_brown=(planks(942, '#5f3d29'), 1.2, .8, 0), door_red=(planks(943, '#8a3127'), 1.2, .8, 0), old_plank=(planks(944, '#8a8172', 8, .7), 1.4, .92, 0),
    site_teal=(solid.corrugated(945, '#467f7c', '#5f9a94', 64, .1), 4.88, .75, 0), site_yellow=(solid.corrugated(946, '#b98a2c', '#cfa444', 64, .06), 4.88, .75, 0), site_white=(solid.corrugated(947, '#b3b0a5', '#cbc8bd', 64, .1), 4.88, .75, 0),
    bronze=(plain(950, '#5f6e5c', .35, .1), .8, .55, .5), gold=(painted(951, '#b98f35', .9, .12, '#7a6a4a'), 1.5, .5, .2), iron_black=(plain(952, '#1f2020', .2, .1), 1, .55, .1), bench_green=(painted(953, '#2f8057', .9, .1), 1, .55, 0), pool_blue=(painted(954, '#2f74a8', .9, .12, '#8c9a9c'), 2.5, .8, 0),
    green_water=(plain(955, '#4f7467', .15, .15), 3, .08, 0), globe=(plain(956, '#efe6cf', 0), 1, .3, 0), dry_grass=(plain(979, '#8d8350', .4), .5, .95, 0), maize=(plain(957, '#cfa646', .3, .3), .5, .9, 0), onion=(plain(958, '#7a3350', .3), .5, .7, 0), potato=(plain(959, '#9a7b55', .3), .5, .95, 0), chilli=(plain(960, '#b5301f', .2), .5, .5, 0),
    lettuce=(plain(961, '#6f9a45', .35), .5, .8, 0), orange_fruit=(plain(962, '#d4812a', .2), .5, .6, 0), fish=(plain(963, '#8f9ba0', .35, .1), .5, .3, .3), red_plastic=(plain(964, '#b5342c', .12), 1, .45, 0), blue_plastic=(plain(965, '#2f62a8', .12), 1, .45, 0), white_plastic=(plain(966, '#d8d5ca', .1), 1, .5, 0),
    candle=(plain(967, '#ffd08a', 0), 1, .5, 0), petal_a=(plain(968, '#c43d5f', .3), .5, .9, 0), petal_b=(plain(969, '#e0c04a', .3), .5, .9, 0), petal_c=(plain(970, '#e6e1d6', .2), .5, .9, 0), petal_d=(plain(971, '#8a55a0', .3), .5, .9, 0),
    glass_a=(plain(972, '#2f6fa0', .2), 1, .15, 0), glass_b=(plain(973, '#b03a35', .2), 1, .15, 0), glass_c=(plain(974, '#d2a035', .2), 1, .15, 0), glass_d=(plain(975, '#3a8a58', .2), 1, .15, 0), coal=(plain(976, '#ff6a2a', .6), .4, .9, 0), warm=(plain(977, '#ffe2b0', 0), 1, .4, 0))
solid.GLOW.update(globe=(1.6, 1.25, .8), candle=(4, 2.2, .8), coal=(1.6, .45, .1), warm=(3.2, 2.2, 1.2))


@contextmanager
def place(b, x=0., y=0., z=0., turn=0., tip=0., roll=0., size=(1, 1, 1)):
    """Like Build.at, but inside the place that holds now, and it goes back by itself."""
    keep = b.move.copy()
    b.at(x, y, z, turn, tip, roll, size)
    b.move = keep@b.move
    yield b
    b.move = keep


def warp(b, f):
    """Move every corner of the piece. For straight lines that lean, so that no joint opens."""
    for parts in b.parts.values():
        for i, (p, n, s, uv) in enumerate(parts):
            parts[i] = (f(p.reshape(-1, 3)).reshape(p.shape), n, s, uv)


def arc(x, z, w, h, n=9):
    """The round head of an opening that is h high: points from right to left."""
    t = np.linspace(0, pi, n)
    r = w/2
    rise = min(r, h*.6)
    return [(x+r*cos(a), z+h-rise+rise*sin(a)) for a in t]


def wall(b, x0, x1, z0, z1, kind, holes=(), deep=.45, band=None, high=1.0, back=False, trim=None, top=True, caps=False):
    """A wall along x with its front at y = 0. Each hole is (x, z, width, height) or (x, z, width, height, 'arch')."""
    cut = lambda lo, hi, more: sorted({round(v, 4) for v in (lo, hi, *more) if lo <= v <= hi})
    xs = cut(x0, x1, [v for o in holes for v in (o[0]-o[2]/2, o[0]+o[2]/2)])
    zs = cut(z0, z1, [v for o in holes for v in (o[1], o[1]+o[3])]+([z0+high] if band else []))
    for a, c in zip(xs, xs[1:]):
        for e, g in zip(zs, zs[1:]):
            if any(abs((a+c)/2-o[0]) < o[2]/2 and o[1] < (e+g)/2 < o[1]+o[3] for o in holes):
                continue
            k = band if band and g <= z0+high+1e-3 else kind
            b.quads([(a, 0, e), (c, 0, e), (c, 0, g), (a, 0, g)], k)
            if back:
                b.quads([(c, deep, e), (a, deep, e), (a, deep, g), (c, deep, g)], k)
    for s, x in ((-1, x0), (1, x1)) if caps else ():
        q = [(x, 0, z0), (x, deep, z0), (x, deep, z1), (x, 0, z1)]
        b.quads(q if s > 0 else q[::-1], kind)
    if top:
        b.quads([(x0, 0, z1), (x1, 0, z1), (x1, deep, z1), (x0, deep, z1)], kind)
    for o in holes:
        x, z, w, h = o[:4]
        l, r, t = x-w/2, x+w/2, z+h
        k = band if band and t <= z0+high else kind
        points = arc(x, z, w, h, (13, 7, 5)[b.level]) if len(o) > 4 else [(r, t), (l, t)]
        s = points[0][1]
        b.quads([(l, 0, z), (l, deep, z), (l, deep, s), (l, 0, s)], k, shade=.8)
        b.quads([(r, deep, z), (r, 0, z), (r, 0, s), (r, deep, s)], k, shade=.8)
        if z > z0:
            b.quads([(l, 0, z), (r, 0, z), (r, deep, z), (l, deep, z)], k)
        for (p, q), (u, v) in zip(points, points[1:]):
            b.quads([(u, 0, v), (p, 0, q), (p, deep, q), (u, deep, v)][::-1], k, shade=.7)
            if len(o) > 4:
                b.quads([(u, 0, v), (p, 0, q), (p, 0, t), (u, 0, t)], k)
                if back:
                    b.quads([(p, deep, q), (u, deep, v), (u, deep, t), (p, deep, t)], k)
        if trim:
            ring = [(r, z), *points, (l, z)]
            for (p, q), (u, v) in zip(ring, ring[1:]):
                b.beam((p, -.02, q), (u, -.02, v), .16, trim, .1)


def sides(b, x0, x1, y0, y1):
    """The four walls of a house: (name, place, half of its length). Use with `place`."""
    cx, cy = (x0+x1)/2, (y0+y1)/2
    return (('front', (cx, y0, 0, 0), (x1-x0)/2), ('right', (x1, cy, 0, pi/2), (y1-y0)/2), ('back', (cx, y1, 0, pi), (x1-x0)/2), ('left', (x0, cy, 0, -pi/2), (y1-y0)/2))


def shell(b, x0, x1, y0, y1, z0, z1, kind, front=(), right=(), behind=(), left=(), band=None, high=1., deep=.45, back=False, trim=None, skip=(), others=None):
    """Four walls. The x of a hole counts from the middle of its wall, to the right when one stands before it."""
    for (name, (x, y, z, turn), half), holes in zip(sides(b, x0, x1, y0, y1), (front, right, behind, left)):
        if name in skip:
            continue
        with place(b, x, y, z, turn):
            k = kind if name == 'front' or not others else others
            wall(b, -half, half, z0, z1, k, holes, deep, band if k == kind else None, high, back, trim if name == 'front' else None)


def door(b, x, z, w, h, kind='door_brown', deep=.3, leaves_=2, ajar=0., studs=False, wicket=False):
    """Plank doors in an opening. They reach behind the wall, so the head can be round."""
    b.box((x-w/2-.1, x+w/2+.1), (deep+.5, deep+.55), (z, z+h+.05), 'dark')
    lw = w/leaves_
    for i in range(leaves_):
        hinge = x-w/2 if i == 0 else x+w/2
        s = 1 if i == 0 else -1
        with place(b, hinge, deep, z, turn=s*ajar if i == leaves_-1 else 0.):
            b.box(sorted((0, s*(lw-.01))), (0, .06), (0, h), kind)
            for q in (.12, h*.45, h*.8):
                b.box(sorted((.05*s, s*(lw-.06))), (-.03, 0), (q, q+.1), kind, shade=.8)
            if studs and not b.level:
                for q in np.arange(.25, h-.2, .32):
                    for u in np.linspace(.14, lw-.14, 4):
                        b.box((s*u-.02, s*u+.02), (-.045, 0), (q, q+.04), 'iron_black')
            if wicket and i == 0:
                b.box((.18, .2), (-.02, .0), (.1, 1.9), 'dark')
                b.box((lw-.16, lw-.14), (-.02, .0), (.1, 1.9), 'dark')
                b.box((.18, lw-.14), (-.02, .0), (1.9, 1.92), 'dark')
            b.box(sorted((s*(lw-.14), s*(lw-.1))), (-.07, 0), (1.0, 1.14), 'iron_black')


def window(b, x, z, w, h, frame='old_plank', deep=.22, style='panes', pane='glass'):
    """What stands in the opening: panes, a grille, or shutters."""
    b.box((x-w/2-.02, x+w/2+.02), (deep, deep+.03), (z, z+h), pane)
    for a in (x-w/2+.03, x, x+w/2-.03):
        b.box((a-.03, a+.03), (deep-.04, deep), (z, z+h), frame)
    for c in (z+.03, z+h*.62, z+h-.03):
        b.box((x-w/2, x+w/2), (deep-.04, deep), (c-.025, c+.025), frame)
    if style == 'grille':
        for a in np.linspace(x-w/2+.06, x+w/2-.06, max(4, int(w/.14))):
            b.rod((a, -.03, z-.03), (a, -.03, z+h+.03), .012, 'iron_black', 4)
        for c in (z+.1, z+h/2, z+h-.1):
            b.box((x-w/2, x+w/2), (-.045, -.015), (c-.015, c+.015), 'iron_black')
    if style == 'shutters':
        for s in (-1, 1):
            with place(b, x+s*w/2, .0, z, turn=s*.35):
                b.box(sorted((0, s*w*.5)), (-.05, -.01), (0, h), frame)
                for q in np.linspace(.1, h-.14, 7):
                    b.box(sorted((s*.05, s*(w*.5-.05))), (-.065, -.05), (q, q+.05), frame, shade=.8)


def slope(b, x0, x1, y0, z0, y1, z1, kind='tile_roof', sag=.07, seed=0., thick=.1, patch=None):
    """One side of a roof, from its low edge at y0 to its ridge at y1. Tiles are real waves when one is near."""
    n = wavy(40+int(seed*10) % 7)
    tiled = kind.startswith('tile')
    wide = .24
    xs = np.arange(x0, x1+.001, wide/4) if tiled and not b.level else np.linspace(x0, x1, max(3, int((x1-x0)/1.2)+1))
    t = np.linspace(0, 1, 7)
    x, v = np.meshgrid(xs, t)
    droop = sag*(1.4*(n(x/9+seed, v*.3+seed)-.5)-np.sin(v*pi)*.9)
    y = y0+(y1-y0)*v
    if tiled and not b.level:
        col = np.floor(x/wide+1e-6)
        y = y+np.where(v == 0, .05*np.sin(col*2.3+seed*7), 0)
    z = z0+(z1-z0)*v+droop
    size = solid.MATERIALS[kind][1]
    long = np.hypot(y1-y0, z1-z0)
    if tiled and not b.level:
        z = z+.055*abs(np.sin(x/wide*pi))
    g = np.stack([x, y, z], -1)
    uv = np.stack([x/size, -v*long/size], -1)
    b.sheet(g, kind, uv=uv, whole=True)
    low = np.stack([x, y0+(y1-y0)*v, z0+(z1-z0)*v+droop-thick], -1)[:, ::-1]
    b.sheet(low, 'old_plank', shade=.55, whole=True)
    b.sheet(np.stack([low[0, ::-1], g[0]]), kind if tiled else 'old_plank', shade=.6, whole=True)
    for c, turn in ((0, 1), (-1, -1)):
        e = np.stack([low[:, ::-1][:, c], g[:, c]], 1)[:, ::turn]
        b.sheet(e, 'old_plank', shade=.7, whole=True)
    if patch:  # sheets of another roof over a hole
        for px, pv, w, h, k in patch:
            o = lambda a, c: (a, y0+(y1-y0)*c, z0+(z1-z0)*c+.09)
            b.quads([o(px, pv), o(px+w, pv), o(px+w, pv+h), o(px, pv+h)], k)


def roof(b, x0, x1, y0, y1, z, rise, kind='tile_roof', over=.5, back=None, seed=0., ends=.25, patch=None, gables=None):
    """Two sides with the ridge along x. The walls end at z. With `gables` it closes the two ends."""
    low, z = z, z+.11  # clear of the walls, also where it sags
    m, run_ = (y0+y1)/2, (y1-y0)/2
    k = rise/run_
    slope(b, x0-ends, x1+ends, y0-over, z-over*k, m, z+rise, kind, seed=seed, patch=patch)
    with place(b, 0, 2*m, 0, pi):
        slope(b, -x1-ends, -x0+ends, y0-over, z-over*k, m, z+rise, back or kind, seed=seed+.3)
    if kind.startswith('tile'):
        for i, x in enumerate(np.arange(x0-ends, x1+ends-.1, .42)) if not b.level else ():
            b.rod((x, m, z+rise+.04), (x+.46, m, z+rise+.07), .11, kind, 8, ends=False)
    else:
        b.box((x0-ends, x1+ends), (m-.16, m+.16), (z+rise-.02, z+rise+.03), 'zinc')
    if gables:
        for x, s in ((x0, -1), (x1, 1)):
            t = [(x, y0, z), (x, y1, z), (x, m, z+rise-.04)]
            b.add([t if s > 0 else t[::-1]], gables)
            q = [(x, y0, low-.02), (x, y1, low-.02), (x, y1, z), (x, y0, z)]
            b.quads(q if s > 0 else q[::-1], gables)


def cross(b, x, y, z, high=1.2, kind='iron_black', w=.07):
    b.beam((x, y, z), (x, y, z+high), w, kind)
    b.beam((x-high*.3, y, z+high*.68), (x+high*.3, y, z+high*.68), w, kind)


def bell(b, x, y, z, r=.42, beam=1.):
    """A bell of green bronze that hangs with its crown at z from a timber yoke."""
    b.beam((x-beam, y, z+.1), (x+beam, y, z+.1), .16, 'old_plank')
    with place(b, x, y, z-2.2*r):
        b.lathe([(r, 0), (r*.97, r*.16), (r*.74, r*.55), (r*.62, r*1.3), (r*.5, r*1.75), (r*.16, r*1.95), (r*.14, r*2.3)], 'bronze', 20)
        b.lathe([(r*.5, r*1.5), (r*.9, 0)], 'dark', 14)
        b.rod((0, 0, r), (0, 0, -r*.12), .03, 'iron', 6)


def clock(b, x, z, r=.65, hour=3.4, y=-.04):
    """A clock on a wall. Two of them never agree."""
    with place(b, x, y, z, tip=pi/2):
        b.lathe([(r*1.12, -.03), (r*1.12, .05), (r, .05)], 'iron_black', 28)
        b.lathe([(r, .03), (.01, .03)], 'white_plastic', 28)
    for i in range(12):
        a = i*pi/6
        b.beam((x+r*.78*sin(a), y-.045, z+r*.78*cos(a)), (x+r*.94*sin(a), y-.045, z+r*.94*cos(a)), .05, 'iron_black', .02)
    for a, long, w in ((hour*pi/6, .5, .07), (hour % 1*2*pi, .8, .05)):
        b.beam((x, y-.06, z), (x+r*long*sin(a), y-.06, z+r*long*cos(a)), w, 'iron_black', .02)


def horn(b, x, y, z, turn=0.):
    """A grey loudspeaker."""
    with place(b, x, y, z, turn=turn, tip=pi/2):
        b.lathe([(.06, -.25), (.07, 0), (.12, .15), (.26, .32), (.27, .34)], 'galv', 14)
        b.lathe([(.26, .33), (.05, .05)], 'dark', 14)


BALL = None


def orbs(b, points, r, kind, flat=1.):
    """Many small round things: fruit, heads of cabbage, balloons."""
    global BALL
    if BALL is None:
        g = (1+5**.5)/2
        v = unit(np.array([(0, s, t*g) for s in (-1, 1) for t in (-1, 1)]+[(s, t*g, 0) for s in (-1, 1) for t in (-1, 1)]+[(t*g, 0, s) for s in (-1, 1) for t in (-1, 1)], float))
        f = solid.ConvexHull(v).simplices
        t = v[f]
        out = (np.cross(t[:, 1]-t[:, 0], t[:, 2]-t[:, 0])*t.mean(1)).sum(1) < 0
        t[out] = t[out][:, ::-1]
        BALL = t
    p = np.asarray(points, float).reshape(-1, 3)
    few = len(p) < 8  # a head stays a head
    grow, skip = (1, 1) if few else ((1, 1), (1.35, 2), (2., 4))[b.level]
    r = np.broadcast_to(r, len(p))[::skip]
    p = p[::skip]
    t = BALL if r.max() < .12 and (len(p) > 7 or b.level) else np.concatenate([unit(q) for q in split(BALL)])
    tris = (t[None]*(1, 1, flat)*r[:, None, None, None]*grow+p[:, None, None]).reshape(-1, 3, 3)
    b.add(tris, kind, normals=np.tile(t, (len(p), 1, 1)), shade=np.repeat(b.rng.uniform(.8, 1.12, len(p)), len(t)))


def split(t):
    a, c, e = t[:, 0], t[:, 1], t[:, 2]
    m, n, o = unit(a+c), unit(c+e), unit(e+a)
    return [np.stack(q, 1) for q in ((a, m, o), (m, c, n), (o, n, e), (m, n, o))]


def heap(b, x, y, z, r, kind, n=40, size=.04, high=.5):
    """Fruit in a heap, r wide."""
    a, d = b.rng.uniform(0, 2*pi, n), r*b.rng.uniform(0, 1, n)**.55
    orbs(b, np.stack([x+d*np.cos(a), y+d*np.sin(a), z+size*.7+(1-d/r)*r*high], 1), size*b.rng.uniform(.85, 1.15, n), kind)
    with place(b, x, y, z):
        b.lathe([(r*.95, 0), (r*.5, r*high*.5), (.01, r*high)], kind, 12, shade=.6)


def flowers(b, x, y, z, r, n=40, size=.05, kinds=('petal_a', 'petal_b', 'petal_c', 'petal_d')):
    """A bunch of flowers with some green."""
    for i, k in enumerate(kinds):
        m = max(2, n//len(kinds))
        a, d = b.rng.uniform(0, 2*pi, m), r*b.rng.uniform(0, 1, m)**.5
        orbs(b, np.stack([x+d*np.cos(a), y+d*np.sin(a), z+b.rng.uniform(0, r*.7, m)], 1), size, k, .6)
    leaves(b, [(x, y, z)], n*3, size*2.6, r*.45)


def cloth_sheet(b, corners, kind, sag=.15, hem=0., n=7):
    """A cover that hangs between four corners (front left, front right, back right, back left)."""
    a, c, d, e = (np.array(q, float) for q in corners)
    u, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n))
    u, v = u[..., None], v[..., None]
    g = (a*(1-u)+c*u)*(1-v)+(e*(1-u)+d*u)*v
    k = wavy(int(b.rng.integers(30)))
    g[..., 2] -= sag*(np.sin(u*pi)*np.sin(v*pi))[..., 0]*(.8+.5*k(u[..., 0], v[..., 0]))
    b.sheet(g, kind)
    b.sheet(g[:, ::-1]-(0, 0, .008), kind, shade=.7)
    if hem:
        low = g[0].copy()
        low[:, 2] -= hem*(.85+.3*(np.arange(n) % 2))
        w = np.stack([low, g[0]])
        b.sheet(w, kind)
        b.sheet(w[:, ::-1]+(0, .008, 0), kind)


def umbrella(b, x, y, z=0., r=1.1, high=2.2, kinds=('red_plastic', 'white_plastic'), tilt=.06):
    with place(b, x, y, z, tip=tilt, roll=tilt*.6):
        b.rod((0, 0, 0), (0, 0, high+.1), .022, 'white_plastic', 6)
        t = np.linspace(0, 2*pi, 9)
        for i in range(8):
            a, c = t[i], t[i+1]
            p = [(r*cos(a), r*sin(a), high-.38), (r*cos(c), r*sin(c), high-.38), (0, 0, high)]
            b.add([p], kinds[i % len(kinds)])
            b.add([p[::-1]], kinds[i % len(kinds)], shade=.7)
            f = [(r*cos(a), r*sin(a), high-.38), (r*cos(c), r*sin(c), high-.38), (r*cos(c), r*sin(c), high-.52), (r*cos(a), r*sin(a), high-.52)]
            b.quads(f, kinds[i % len(kinds)])
            b.quads(f[::-1], kinds[i % len(kinds)])
    with place(b, x, y, z):
        b.lathe([(.24, 0), (.24, .1), (.05, .16)], 'concrete', 12)


def chair(b, x, y, z=0., turn=0., kind='red_plastic'):
    """A plastic chair."""
    with place(b, x, y, z, turn):
        b.box((-.22, .22), (-.21, .21), (.42, .45), kind)
        b.quads([(-.22, .2, .45), (.22, .2, .45), (.2, .3, .84), (-.2, .3, .84)], kind)
        b.quads([(.22, .22, .45), (-.22, .22, .45), (-.2, .32, .84), (.2, .32, .84)], kind)
        for sx in (-1, 1):
            for sy in (-1, 1):
                b.beam((sx*.2, sy*.18, .43), (sx*.24, sy*.23, 0), .035, kind)
            b.beam((sx*.23, -.2, .64), (sx*.22, .26, .66), .04, kind)
            b.beam((sx*.23, -.2, .44), (sx*.23, -.2, .64), .035, kind)


def stool(b, x, y, z=0., kind='blue_plastic'):
    with place(b, x, y, z):
        b.lathe([(.18, 0), (.14, .4), (.15, .42), (.01, .42)], kind, 8)


def bucket(b, x, y, z=0., kind='blue_plastic', r=.15, high=.3, inside='dark'):
    with place(b, x, y, z):
        b.lathe([(r*.8, 0), (r, high), (r*.92, high), (r*.9, high*.75), (.01, high*.75)], kind, 14)
        b.lathe([(r*.9, high*.78), (.01, high*.78)], inside, 14)


def gas(b, x, y, z=0., kind='tank_blue' if 'tank_blue' in solid.MATERIALS else 'blue'):
    with place(b, x, y, z):
        b.lathe([(.13, 0), (.15, .05), (.15, .42), (.1, .52), (.1, .62), (.01, .62)], kind, 14)


def sack(b, x, y, z=0., r=.24, high=.55, kind='cloth_a', top=None):
    with place(b, x, y, z, turn=x*3):
        b.lathe([(r*.85, 0), (r*1.05, high*.3), (r, high*.75), (r*.85, high)], kind, 10)
        if top:
            b.lathe([(r*.86, high*.96), (.01, high*1.15)], top, 10)
        else:
            b.lathe([(r*.85, high), (r*.25, high*1.15), (.01, high*1.3)], kind, 10)


def sagging(b, a, c, kind='rubber', r=.012, drop=.3, n=9):
    """A cable between two points."""
    a, c = np.array(a, float), np.array(c, float)
    t = np.linspace(0, 1, n)[:, None]
    p = a*(1-t)+c*t
    p[:, 2] -= (drop*4*t*(1-t))[:, 0]
    b.pipe(p, r, kind, 4, ends=False)


def meter(b, x, z=1.05, y=0.):
    """The box of the power meter with its cable, straight on the plaster."""
    b.box((x-.13, x+.13), (y-.1, y), (z, z+.34), 'galv')
    b.pipe([(x, y-.03, z+.34), (x+.03, y-.03, z+1.1), (x-.02, y-.03, z+2.0)], .014, 'rubber', 4)


def sign(b, text, x, z, w, h, y=-.06):
    """A flat board over a door."""
    b.box((x-w/2, x+w/2), (y, y+.05), (z, z+h), 'old_plank')
    b.board(text, (x-w/2, y-.006, z), (x+w/2, y-.006, z), (x-w/2, y-.006, z+h))


def under_eave(b, x0, x1, z, y=-.06, n=3):
    """Cables that run along the wall, loose."""
    for i in range(n):
        xs = np.linspace(x0, x1, 7)
        b.pipe([(x, y-.02*i, z-.07*i+b.rng.normal(0, .03)) for x in xs], .013, 'rubber', 4, ends=False)
