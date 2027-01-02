"""The mining kit of Las Flores as GLB files. The plan is in MINING_KIT.md.

This file has the first nine. The others are in mine_pit.py, mine_plant.py and mine_old.py.

Needs numpy, scipy and pillow. From the repository root:
    python tools/mine_kit/pieces.py target/mine_kit [NAME...]
"""
from math import cos, pi, radians, sin, tan
from pathlib import Path
import sys

import numpy as np

from solid import Build, noise, save, step, unit


def wavy(seed, size=256):
    """Noise that repeats, to be read at any point of the unit square."""
    n = noise(np.random.default_rng(seed), size, 1.3, 1, 40)

    def read(u, v):
        i, j = np.mod(np.asarray(v)*size, size), np.mod(np.asarray(u)*size, size)
        a, b = np.floor(i).astype(int), np.floor(j).astype(int)
        f, g = i-a, j-b
        c, d = (a+1) % size, (b+1) % size
        return (n[a, b]*(1-f)+n[c, b]*f)*(1-g)+(n[a, d]*(1-f)+n[c, d]*f)*g
    return read


def rail(b, points, kind='yellow', high=1.05, gap=1.6):
    """A handrail with a knee bar along a path."""
    for p, q in zip(points, points[1:]):
        p, q = np.asarray(p, float), np.asarray(q, float)
        n = max(1, round(np.linalg.norm(q-p)/gap))
        for h in (high, high*.52):
            b.beam(p+(0, 0, h), q+(0, 0, h), .05, kind)
        for i in range(n+1):
            at = p+(q-p)*i/n
            b.beam(at, at+(0, 0, high), .05, kind)


def wheel(b, x, y, side):
    """A tyre of 3.81 x 1.36 m with worn lugs, and its rim."""
    b.at(x, y, 1.905, roll=side*pi/2)
    turns, rows = 84, np.array([-.66, -.68, -.6, -.3, 0, .3, .6, .68, .66])
    radius = np.array([1.1, 1.6, 1.83, 1.9, 1.905, 1.9, 1.83, 1.6, 1.1])
    t = np.linspace(0, 2*pi, turns+1)
    grid = []
    for w, r in zip(rows, radius):
        cut = np.mod(np.arange(turns+1)+(2 if w > 0 else 0)+round(abs(w)*4), 4) < 1
        q = r-(.11*cut if .2 < abs(w) < .67 else 0)
        grid.append(np.stack([q*np.cos(t), q*np.sin(t), np.full_like(t, w)], 1))
    b.sheet(grid, 'tyre', smooth=False, shade=.95)
    b.lathe([(1.12, .6), (1.02, .62), (.98, .35), (.62, .22), (.58, .5), (.3, .56), (.02, .56)], 'yellow', 28)
    b.lathe([(.02, -.5), (1.1, -.5)][::-1], 'steel', 20)
    for i in range(12):
        b.at(x, y, 1.905, roll=side*pi/2)
        a = i*pi/6
        b.rod((.82*cos(a), .82*sin(a), .25), (.82*cos(a), .82*sin(a), .36), .05, 'steel', 6)
    b.at()


def chassis(b):
    """Wheels, frame, nose, deck and the boarded cab of the large trucks."""
    for s in (-1, 1):
        wheel(b, s*3.62, -4.05, s)
        for x in (2.25, 3.72):
            wheel(b, s*x, 3.15, s)
        b.box(sorted((s*.75, s*1.25)), (-6.6, 6.2), (1.75, 2.75), 'yellow')
        b.rod((s*1.9, -4.05, 1.9), (s*1.75, -3.7, 4.0), .24, 'steel', 12)
        b.rod((s*1.1, 1.0, 2.2), (s*1.35, .1, 4.3), .2, 'bare', 12)
        b.rod((s*1.1, 4.6, 2.2), (s*1.1, 5.1, 3.9), .18, 'bare', 12)
    b.rod((-3.4, -4.05, 1.9), (3.4, -4.05, 1.9), .34, 'steel', 14)
    b.rod((-3.6, 3.15, 1.9), (3.6, 3.15, 1.9), .62, 'steel', 18)
    b.box((-1.1, 1.1), (1.6, 4.4), (1.3, 2.6), 'steel')
    b.at(-2.05, -1.0, 2.2, tip=pi/2).lathe([(.02, -1.3), (.72, -1.3), (.72, 1.3), (.02, 1.3)], 'yellow', 20)
    b.at(2.05, -1.0, 2.2, tip=pi/2).lathe([(.02, -1.0), (.55, -1.0), (.55, 1.0), (.02, 1.0)], 'steel', 20)
    b.at()
    # Nose: bumper, radiator with its grille, lamps.
    b.box((-3.3, 3.3), (-7.5, -6.7), (1.15, 1.75), 'yellow')
    b.box((-1.75, 1.75), (-7.2, -3.0), (1.75, 3.95), 'yellow')
    b.box((-1.5, 1.5), (-7.26, -7.2), (1.95, 3.75), 'dark')
    for z in np.linspace(2.0, 3.7, 14):
        b.box((-1.5, 1.5), (-7.31, -7.24), (z, z+.045), 'bare')
    for x in (-2.9, -2.35, 2.35, 2.9):
        b.at(x, -7.5, 1.47, tip=pi/2).lathe([(.15, -.1), (.17, .03), (.02, .03)], 'lamp', 12)
    b.at()
    # Deck with rails, two stairs across the nose.
    b.box((-4.7, 4.7), (-7.15, -2.95), (3.95, 4.12), 'steel')
    rail(b, [(-4.62, -3.0, 4.12), (-4.62, -7.08, 4.12), (-2.9, -7.08, 4.12)])
    rail(b, [(4.62, -3.0, 4.12), (4.62, -7.08, 4.12), (2.9, -7.08, 4.12)])
    rail(b, [(-1.9, -7.08, 4.12), (1.9, -7.08, 4.12)])
    for s in (-1, 1):
        foot, top = np.array([s*3.5, -7.62, .95]), np.array([s*1.95, -7.42, 4.1])
        for q in (-.3, .3):
            b.beam(foot+(0, q, 0), top+(0, q, 0), .07, 'yellow', .2)
            b.beam(foot+(0, q, 1.0), top+(0, q, 1.0), .05, 'yellow')
            b.beam(foot+(0, q, 0), foot+(0, q, 1.0), .05, 'yellow')
            b.beam(top+(0, q, 0), top+(0, q, 1.0), .05, 'yellow')
        for t in np.linspace(.04, .96, 11):
            c = foot+(top-foot)*t
            b.box((c[0]-.13, c[0]+.13), (c[1]-.3, c[1]+.3), (c[2]-.02, c[2]+.02), 'steel')
        for y in (-5.0, -3.6):
            b.beam((s*4.3, y, 3.95), (s*1.75, y, 2.9), .16, 'steel')
    # The cab nobody needs any more, and the cabinets that drive instead.
    b.box((1.15, 3.45), (-6.55, -4.5), (4.12, 6.05), 'yellow')
    b.box((1.05, 3.55), (-6.7, -4.4), (6.05, 6.17), 'yellow')
    b.box((1.3, 3.3), (-6.6, -6.55), (5.05, 5.85), 'glass')
    b.box((3.45, 3.5), (-6.35, -4.75), (5.0, 5.85), 'glass')
    for z, lean in ((5.1, .03), (5.37, -.05), (5.63, .04)):
        b.beam((1.2, -6.64, z-lean), (3.42, -6.64, z+lean+.03), .05, 'wood', .2)
        b.beam((3.54, -6.4, z+.05), (3.54, -4.7, z-lean), .05, 'wood', .2)
    for x, y in ((-3.5, -6.3), (-2.2, -6.3), (-3.5, -4.9)):
        b.box((x, x+1.15), (y, y+1.2), (4.12, 5.75), 'steel')
        for z in np.linspace(4.5, 5.4, 6):
            b.box((x+.15, x+1.0), (y-.02, y), (z, z+.05), 'dark')
    for s in (-1, 1):
        for y in (-7.0,):
            b.rod((s*4.35, y, 4.1), (s*4.35, y, 5.65), .05, 'steel', 8)
            b.at(s*4.35, y, 5.65).lathe([(.05, 0), (.2, .02), (.2, .2), (.16, .22), (.16, .36), (.2, .38), (.1, .46), (.02, .46)], 'bare', 14)
            b.at().box((s*4.35-.13, s*4.35+.13), (y-.24, y-.12), (5.2, 5.42), 'dark')
        b.at(s*4.35, -3.3, 4.12).lathe([(.06, 0), (.06, .9), (.1, .9), (.1, 1.12), (.02, 1.12)], 'green_lamp', 10)
        b.at()


def haul_truck():
    """A driverless haul truck, thirty years old: 15.1 x 9.8 x 7.7 m. The cab is boarded up, and sensors stand on the old deck."""
    b = Build(3)
    chassis(b)
    # The tub: a shell with ribs outside, scraped steel inside.
    side = np.array([(-2.3, 3.75), (6.3, 4.35), (7.55, 5.05), (7.45, 6.35), (-3.1, 7.0)])
    wide, skin = 4.72, .1
    for s in (-1, 1):
        for x, kind, way in ((s*wide, 'yellow', s), (s*(wide-skin), 'bare', -s)):
            ring = np.array([(x, y, z) for y, z in side])
            tris = np.array([(ring[0], ring[i], ring[i+1]) for i in range(1, 4)])
            b.add(tris if way > 0 else tris[:, ::-1], kind)
        for y in np.linspace(-1.9, 6.6, 8):
            low = np.interp(y, side[:3, 0], side[:3, 1])
            high = np.interp(y, [-3.1, 7.45], [7.0, 6.35])
            b.beam((s*(wide+.1), y, low+.05), (s*(wide+.1), y, high), .22, 'yellow', .26)
        b.beam((s*(wide+.02), -3.1, 7.02), (s*(wide+.02), 7.45, 6.37), .34, 'yellow', .26)
        b.beam((s*(wide+.05), -2.3, 3.8), (s*(wide+.05), 6.3, 4.4), .28, 'yellow', .26)
    floor = [(-3.1, 7.0), (-2.3, 3.75), (6.3, 4.35), (7.55, 5.05)]
    for (y, z), (v, w) in zip(floor, floor[1:]):
        b.quads([(-wide, y, z), (-wide, v, w), (wide, v, w), (wide, y, z)], 'yellow')
        b.quads([(-wide, y+.1, z+.12), (wide, y+.1, z+.12), (wide, v+.1, w+.12), (-wide, v+.1, w+.12)], 'bare')
    b.beam((-wide, 7.55, 5.0), (wide, 7.55, 5.0), .22, 'bare')
    for y in (0., 2., 5.3):
        z = np.interp(y, [-2.3, 6.3], [3.75, 4.35])
        b.beam((-wide, y, z-.16), (wide, y, z-.16), .3, 'yellow', .3)
    b.box((-1.3, 1.3), (-1.9, 5.8), (2.9, 3.8), 'steel')
    # Canopy over the deck, with a number that has been painted over once.
    b.quads([(-wide, -3.1, 7.0), (wide, -3.1, 7.0), (wide-.3, -7.35, 7.35), (-wide+.3, -7.35, 7.35)][::-1], 'yellow')
    b.quads([(-wide, -3.0, 6.82), (wide, -3.0, 6.82), (wide-.3, -7.35, 7.2), (-wide+.3, -7.35, 7.2)], 'steel')
    b.beam((-wide+.3, -7.35, 7.3), (wide-.3, -7.35, 7.3), .2, 'yellow', .5)
    for s in (-1, 1):
        b.beam((s*(wide-.02), -3.1, 6.95), (s*(wide-.32), -7.35, 7.28), .16, 'yellow', .36)
    for x in np.linspace(-3.6, 3.6, 5):
        b.beam((x, -3.2, 7.06), (x*.95, -7.2, 7.4), .18, 'yellow', .2)
    b.board('#c49a3a|#1f1d1a|E-17', (-1.5, -7.46, 7.08), (1.5, -7.46, 7.08), (-1.5, -7.46, 7.53))
    for s in (-1, 1):
        p = [(s*(wide+.24), y, z) for y, z in ((1.0, 5.0), (4.6, 5.0), (1.0, 5.9))]
        if s < 0:
            p = [(s*(wide+.24), y, z) for y, z in ((4.6, 5.0), (1.0, 5.0), (4.6, 5.9))]
        b.board('#d2b36a|#8c2a22|MINERA ESTRELLA', *p)
        # Folded arms for the wire on the ramp.
        b.beam((s*1.5, -6.9, 7.5), (s*1.5, -3.6, 7.62), .09, 'steel')
        b.beam((s*1.5, -3.6, 7.62), (s*1.5, -6.6, 7.68), .07, 'red')
        b.beam((s*1.5-.55, -6.6, 7.69), (s*1.5+.55, -6.6, 7.69), .07, 'bare')
    # The load.
    u, v = np.meshgrid(np.linspace(-1, 1, 22), np.linspace(-1, 1, 30))
    n = wavy(8)
    heap = 5.35+1.9*np.cos(np.clip(u, -1, 1)*pi/2.4)*np.cos(np.clip(v, -1, 1)*pi/2.5)+.35*(n(u*.4, v*.4)-.5)
    grid = np.stack([u*(wide-.12), 2.1+v*4.7, heap-.35*(v > .7)*(v-.7)*3], -1)
    b.sheet(grid, 'ore', smooth=False)
    rng = b.rng
    b.rocks([(x, y, 6.75-.09*x*x-.05*(y-2)**2, rng.uniform(.3, .8)) for x, y in zip(rng.uniform(-3, 3, 26), rng.uniform(-1, 5, 26))], 'ore')
    return b


def wall(b, place):
    """A step of the pit: a shelf, a face and fallen rock. `place` bends x, y and z, and the pattern repeats after 24 m of x."""
    back = 15/tan(radians(67))
    xs = np.linspace(-12, 12, 73)
    u = xs/24
    s = np.r_[np.linspace(0, .999, 9), np.linspace(1, 2, 34)]  # 0 to 1 is the shelf, 1 to 2 the face
    n, m, k = wavy(1), wavy(2), wavy(3)
    grid, shade = [], []
    for q in s:
        up = np.clip(q-1, 0, 1)
        y, z = np.where(q < 1, -8+8*q, up*back)*np.ones_like(xs), up*15*np.ones_like(xs)
        inside = sin(pi*up)**.5 if q > 1 else 0
        block = np.round(5*n(u*3, up*.22+.1))/5
        y = y+inside*(2.3*(block-.5)+.9*(m(u*4, up*.45)-.5)+.5*(k(u*3, up*1.5)-.5))+(.8*(n(u, .9)-.5) if q >= 1 else .8*(n(u, .9)-.5)*q)
        # Rock that has fallen from the face lies at its foot in cones, and the edge of the shelf is broken.
        cone = 3.3*np.clip(1-abs(np.mod(u*3+.2*np.sin(2*pi*u), 1)-.5)*2.6, 0, 1)+.9*k(u, .3)
        if q < 1:
            z = z+cone*step(q, .45, 1.)*.75-.5*(1-step(q, 0, .2))*n(u*3, .5)+.12*(k(u*3, q)-.5)
        else:
            z = np.maximum(z, cone*.75*(1-up*3)+up*6) if up < .33 else z
            z = z-(up > .96)*.7*n(u*3, .5)
        grid.append(place(xs, y, z))
        shade.append((.86+.2*k(u*2, q*.5))*(1.06 if q < 1 else .9+.14*step(up, 0, .5)))
    grid, shade = np.array(grid), np.array(shade)
    b.sheet(grid[:14], 'rubble', shade=shade[:14], smooth=False)
    b.sheet(grid[13:], 'rock', shade=shade[13:], smooth=False)
    rng = b.rng
    b.rocks([(*place(np.array([rng.uniform(-11, 11)]), -rng.uniform(.5, 6.5), np.array([.25]))[0], rng.uniform(.3, 1.5)) for _ in range(46)], 'rock')


def pit_bench():
    """24 m of a pit wall: a shelf of 8 m, then a face of 15 m at 67 degrees. Side by side it repeats. The next step goes 14.4 m back and 15 m up."""
    b = Build(4)
    wall(b, lambda x, y, z: np.stack(np.broadcast_arrays(x, y, z), 1))
    return b


def road(b, place):
    """The cross section of a haul road along x. `place` bends it, and the pattern repeats after 24 m."""
    xs, ys = np.linspace(-12, 12, 49), np.linspace(-18, 18, 145)
    x, y = np.meshgrid(xs, ys)
    n, m = wavy(21), wavy(22)
    z = .35*(1-(y/14)**2)*(abs(y) < 14)
    ruts = sum(np.exp(-((y-c)/.9)**2) for c in (-9.6, -4.0, 2.0, 7.6))
    z = z-.07*ruts+.1*(n(x/24, y/24)-.5)
    ridge = np.clip(1-abs(y-14.2)/3.8, 0, 1)*3.0*(.86+.24*n(x/24*2, .3))+.5*np.clip(1-abs(y-14.2)/4.2, 0, 1)*(m(x/24*4, y/10)-.3)
    z = np.maximum(z, ridge)-.45*np.exp(-((y+15)/.9)**2)
    wet = step(n(x/24, y/80+.4), .3, .55)*ruts
    shade = 1.04-.36*wet-.1*ruts+.14*(m(x/24*2, y/20)-.5)
    grid = place(x, y, z)
    cut = np.searchsorted(ys, 10.6)
    b.sheet(grid[:cut+1], 'dirt', shade=shade[:cut+1])
    b.sheet(grid[cut:], 'rubble', shade=1.02, smooth=False)
    rng = b.rng
    spot = lambda x, y, z: place(np.array([x]), np.array([y]), np.array([z]))[0]
    b.rocks([(*spot(rng.uniform(-11.5, 11.5), 10.4-abs(rng.normal(0, .8)), 0), rng.uniform(.15, .6)) for _ in range(34)], 'rubble')
    b.rocks([(*spot(rng.uniform(-11.5, 11.5), 14.2+rng.normal(0, 1.2), 2.), rng.uniform(.4, 1.1)) for _ in range(24)], 'rubble')


def haul_road():
    """24 m of a haul road, 36 m wide: a crown, wheel bands that water has darkened, a ditch on one side and a berm of 2.9 m on the other."""
    b = Build(5)
    road(b, lambda x, y, z: np.stack([x, y, z], -1))
    return b


def gallery(b, x0=-6., x1=6.):
    """Trusses, walkways, belt and cover of a conveyor, from x0 to x1."""
    wide, high = 2.0, 2.7
    bays = np.linspace(x0, x1, round((x1-x0)/2)+1)
    for s in (-1, 1):
        for z in (0, high):
            b.beam((x0, s*wide, z), (x1, s*wide, z), .2, 'yellow')
        for i, x in enumerate(bays):
            b.beam((x, s*wide, 0), (x, s*wide, high), .12, 'yellow')
            if i < len(bays)-1:
                up = i % 2
                b.beam((x, s*wide, high*up), (bays[i+1], s*wide, high*(1-up)), .1, 'yellow')
        b.box((x0, x1), sorted((s*1.0, s*1.9)), (.1, .15), 'steel')
        rail(b, [(x0, s*1.02, .15), (x1, s*1.02, .15)], 'steel', 1., 2)
    for x in bays:
        b.beam((x, -wide, 0), (x, wide, 0), .16, 'yellow')
        b.beam((x, -wide, high), (x, wide, high), .1, 'yellow')
    for x in np.arange(x0+.75, x1, 1.5):
        b.beam((x, -.95, .1), (x, -.95, .95), .07, 'steel')
        b.beam((x, .95, .1), (x, .95, .95), .07, 'steel')
        b.rod((x, -.3, .78), (x, .3, .78), .075, 'bare', 8)
        b.rod((x, .32, .8), (x, .86, 1.0), .075, 'bare', 8)
        b.rod((x, -.86, 1.0), (x, -.32, .8), .075, 'bare', 8)
    across = np.array([(-.86, 1.1), (-.3, .87), (.3, .87), (.86, 1.1)])
    b.sheet([[(x, y, z) for y, z in across] for x in (x0, x1)][::-1], 'belt', smooth=False)
    b.sheet([[(x, y, z-.03) for y, z in across] for x in (x0, x1)], 'belt', smooth=False)
    b.quads([(x0, -.8, .45), (x1, -.8, .45), (x1, .8, .45), (x0, .8, .45)], 'belt')
    n, xs, vs = wavy(31), np.linspace(x0, x1, 37), np.linspace(-.62, .62, 7)
    b.sheet([[(x, y, 1.0+.24*(1-(y/.62)**2)*(.75+.6*n((x-x0)/(x1-x0), y*.4+.5))) for x in xs] for y in vs], 'ore', smooth=False)
    # A curved cover of sheets. One is gone.
    t = np.linspace(.12, pi-.12, 9)
    for i, (x, w) in enumerate(zip(bays, bays[1:])):
        if i != 3:
            rows = [[(x if q else w, -cos(a)*1.25, 1.05+sin(a)*1.25) for a in t] for q in (0, 1)]
            uv = [[(q*(w-x)/4.88, a*1.25/4.88) for a in t] for q in (0, 1)]
            b.sheet(rows, 'zinc', uv=uv)
            b.sheet([r[::-1] for r in rows], 'zinc', uv=[u[::-1] for u in uv], shade=.6)
        b.pipe([(x, -cos(a)*1.27, 1.05+sin(a)*1.27) for a in t], .03, 'steel', 5)
    b.pipe([(x0, 1.75, 2.45), (x1, 1.75, 2.45)], .05, 'steel', 6)
    b.box((-.25, .25), (-1.95, -1.8), (2.3, 2.42), 'lamp')


def conveyor_gallery():
    """12 m of a covered conveyor: yellow trusses 4 m wide, a belt of 1.7 m with ore, a walkway on both sides. The origin is under its middle."""
    b = Build(6)
    gallery(b)
    return b


def conveyor_trestle():
    """A lattice leg for the conveyor, 18 m high, on four concrete feet. Sink it in the ground or make it shorter for a lower one."""
    b = Build(7)
    high, top, foot = 18., (.9, 2.0), (1.9, 3.3)
    at = lambda sx, sy, z: np.array([sx*(foot[0]+(top[0]-foot[0])*z/high), sy*(foot[1]+(top[1]-foot[1])*z/high), z])
    levels = [.5, 4.6, 8.6, 12.3, 15.4, 17.85]
    for sx in (-1, 1):
        for sy in (-1, 1):
            b.beam(at(sx, sy, .4), at(sx, sy, high-.15), .32, 'yellow')
            c = at(sx, sy, 0)
            b.box((c[0]-.7, c[0]+.7), (c[1]-.7, c[1]+.7), (-.6, .42), 'concrete')
            b.box((c[0]-.32, c[0]+.32), (c[1]-.32, c[1]+.32), (.42, .48), 'steel')
    for z, w in zip(levels, levels[1:]):
        for s in (-1, 1):
            for p, q in ((at(-1, s, z), at(1, s, w)), (at(1, s, z), at(-1, s, w)), (at(s, -1, z), at(s, 1, w)), (at(s, 1, z), at(s, -1, w))):
                b.beam(p, q, .13, 'yellow')
            b.beam(at(-1, s, w), at(1, s, w), .17, 'yellow')
            b.beam(at(s, -1, w), at(s, 1, w), .17, 'yellow')
    for s in (-1, 1):
        b.beam((s*.9, -2.35, high-.1), (s*.9, 2.35, high-.1), .3, 'yellow')
    # A ladder with hoops on one leg.
    lo, hi = at(1, -1, .5)+(.45, 0, 0), at(1, -1, 17.4)+(.45, 0, 0)
    for q in (-.22, .22):
        b.beam(lo+(0, q, 0), hi+(0, q, 0), .05, 'steel')
    for t in np.linspace(0, 1, 52):
        c = lo+(hi-lo)*t
        b.beam(c+(0, -.22, 0), c+(0, .22, 0), .03, 'steel')
    for t in np.linspace(.15, 1, 12):
        c = lo+(hi-lo)*t
        b.pipe([c+(.36*sin(a), .36*-cos(a), 0) for a in np.linspace(0, pi, 7)], .02, 'steel', 4)
    return b


def ore_dome():
    """A dome over the ore pile, 117 m wide and 47 m high, with a mouth at the top for the conveyor, a gate and a ring wall."""
    b = Build(8)
    wide, high, wall = 58.5, 47., 2.2
    cap = high-wall
    r = (wide**2+cap**2)/(2*cap)
    last = np.arcsin(min(1, wide/r)) if cap < r else pi-np.arcsin(wide/r)
    turns, rings = 96, 30
    a = np.linspace(0, 2*pi, turns+1)
    t = np.linspace(last, .085, rings+1)
    grid = [np.stack([r*sin(q)*np.cos(a), r*sin(q)*np.sin(a), np.full_like(a, high-r+r*cos(q))], 1) for q in t]
    normal = [np.stack([sin(q)*np.cos(a), sin(q)*np.sin(a), np.full_like(a, cos(q))], 1) for q in t]
    uv = [np.stack([np.arange(turns+1)/2, np.full(turns+1, -i/2)], 1) for i in range(rings+1)]
    low = np.clip(np.linspace(.72, 1.1, rings+1), 0, 1.02)
    b.sheet(grid, 'panel', normals=normal, uv=uv, shade=low[:, None]*np.ones((1, turns+1)))
    b.lathe([(wide+.5, -1), (wide+.5, wall), (wide-.3, wall+.15)], 'concrete', 96)
    for i in range(24):
        q = i*2*pi/24+pi/24
        b.at(0, 0, 0, turn=q).box((wide+.3, wide+1.6), (-.45, .45), (-1, wall+.9), 'concrete')
    # Head house: the belt arrives from +x and drops its ore through the top.
    b.at().lathe([(5.4, high-.7), (5.4, high+1.0), (5.0, high+1.1)], 'steel', 28)
    b.box((-4.6, 5.6), (-3.1, 3.1), (high+.9, high+6.2), 'blue')
    b.box((-4.9, 5.9), (-3.4, 3.4), (high+6.2, high+6.45), 'zinc')
    b.box((5.58, 5.64), (-2.1, 2.1), (high+1.3, high+4.4), 'dark')
    for y in (-3.13, 3.13):
        for x in (-3, 0, 3):
            b.box((x-.7, x+.7), (min(y, y*.99), max(y, y*1.003)), (high+3.6, high+4.8), 'glass')
    rail(b, [(-5.4, -4.6, high+1.05), (5.4, -4.6, high+1.05)], 'yellow', 1.1, 2)
    rail(b, [(-5.4, 4.6, high+1.05), (5.4, 4.6, high+1.05)], 'yellow', 1.1, 2)
    # A stair along the skin.
    for q, w in zip(t, t[1:]):
        p, e = (np.array([-.9, -(r+.7)*sin(v), high-r+(r+.7)*cos(v)]) for v in (q, w))
        for x in (0, 1.1):
            b.beam(p+(x, 0, 0), e+(x, 0, 0), .12, 'yellow', .3)
            b.beam(p+(x, 0, 1.1), e+(x, 0, 1.1), .06, 'yellow')
            b.beam(p+(x, 0, 0), p+(x, 0, 1.1), .06, 'yellow')
        b.quads([p, p+(1.1, 0, 0), e+(1.1, 0, 0), e], 'steel')
    # Gate for loaders.
    b.at(turn=-pi/3-pi/2)
    b.box((-5.2, 5.2), (-wide-4.5, -wide+6), (-1, 7.4), 'blue')
    b.box((-5.5, 5.5), (-wide-4.8, -wide+6), (7.4, 7.65), 'zinc')
    b.box((-4, 4), (-wide-4.56, -wide-4.5), (0, 6.2), 'zinc')
    b.board('#c9a53a|#1d1b18|PELIGRO|POLVO EN SUSPENSIÓN', (-3, -wide-4.6, 6.35), (3, -wide-4.6, 6.35), (-3, -wide-4.6, 7.25))
    b.at()
    return b


def rack(b, broken=False):
    """Frames, beams and the pipes that are whole."""
    for x in (-5.4, 0, 5.4):
        for y in (-2, 2):
            b.beam((x, y, .3), (x, y, 6.2), .28, 'steel')
            b.box((x-.45, x+.45), (y-.45, y+.45), (-.5, .32), 'concrete')
        for z in (3.1, 5.0):
            b.beam((x, -2.5, z), (x, 2.5, z), .26, 'steel')
        b.beam((x, -2, 6.1), (x, 2, 6.1), .18, 'steel')
    for y in (-2, 2):
        for z in (3.1, 5.0):
            b.beam((-6, y, z-.3), (6, y, z-.3), .2, 'steel')
        b.beam((-5.4, y, .5), (0, y, 2.9), .1, 'steel')
    b.box((-6, 6), (-.9, .9), (6.18, 6.25), 'steel')
    for s in (-1, 1):
        rail(b, [(-6, s*.9, 6.25), (6, s*.9, 6.25)], 'yellow', 1.05, 2)
    for y, r, kind in ((1.35, .2, 'blue'), (.75, .12, 'bare'), (.35, .12, 'bare')):
        b.pipe([(-6, y, 3.23+r), (6, y, 3.23+r)], r, kind, 14, ends=False)
    for y, r, kind in ((-1.5, .16, 'steel'), (-1.0, .16, 'steel'), (-.3, .28, 'zinc'), (1.5, .1, 'red')):
        b.pipe([(-6, y, 5.13+r), (6, y, 5.13+r)], r, kind, 14, ends=False)
    b.box((-6, 6), (.5, 1.2), (5.13, 5.16), 'zinc')
    for i in range(7):
        b.pipe([(x, .55+i*.09, 5.2+.02*sin(x*2+i)) for x in np.linspace(-6, 6, 13)], .03, 'dark', 5, ends=False)


def flange(b, x, y, z, r):
    b.at(x, y, z, roll=pi/2).lathe([(r, -.09), (r+.16, -.09), (r+.16, .09), (r, .09)], 'bare', 20)
    for i in range(10):
        a = i*2*pi/10
        b.rod(((r+.09)*cos(a), (r+.09)*sin(a), -.15), ((r+.09)*cos(a), (r+.09)*sin(a), .15), .03, 'iron', 6)
    b.at()


def pipe_rack():
    """12 m of the pipe rack at the lithium plant, 6.2 m high with a walkway on top. The two red-brown pipes carry the product under high pressure."""
    b = Build(9)
    rack(b)
    for y in (-1.35, -.45):
        b.pipe([(-6, y, 3.58), (6, y, 3.58)], .35, 'oxide', 20, ends=False)
        for x in (-3, 3):
            flange(b, x, y, 3.58, .35)
    b.at(1.6, -1.35, 3.58).lathe([(.2, .3), (.3, .36), (.3, .6), (.12, .7), (.05, .72), (.05, 1.15)], 'blue', 14)
    b.at(1.6, -1.35, 4.72).lathe([(.28, -.02), (.33, 0), (.28, .02)], 'red', 20)
    b.at()
    for a in (0, pi/3, 2*pi/3):
        b.beam((1.6-.3*cos(a), -1.35-.3*sin(a), 4.72), (1.6+.3*cos(a), -1.35+.3*sin(a), 4.72), .03, 'red')
    b.board('#c9a53a|#1d1b18|HIDRÓXIDO DE LITIO|ALTA PRESIÓN', (-5.1, -2.64, 2.3), (-3.3, -2.64, 2.3), (-5.1, -2.64, 3.0))
    return b


def pipe_burst():
    """The same rack where the pipes burst on 15 August 2052: torn steel, yellow crust on the ground, and what the families left there."""
    b = Build(10)
    rack(b)
    b.pipe([(-6, -.45, 3.58), (6, -.45, 3.58)], .35, 'oxide', 20, ends=False, shade=.8)
    for x in (-3, 3):
        flange(b, x, -.45, 3.58, .35)
    rng = b.rng
    # Both ends of the burst pipe bend away from the hole and open like a flower.
    for s in (-1, 1):
        path = [(s*6, -1.35, 3.58), (s*3.6, -1.35, 3.58), (s*2.7, -1.5, 3.55), (s*2.0, -1.95, 3.7+.25*s), (s*1.65, -2.3, 3.85+.45*s)]
        b.pipe(path, .35, 'oxide', 20, ends=False, shade=.75)
        b.pipe([np.array(p)+(0, 0, 0) for p in path], .33, 'dark', 20, ends=False)
        flange(b, s*3.9, -1.35, 3.58, .35)
        c, way = np.array(path[-1]), unit(np.array(path[-1])-path[-2])
        side, up = unit(np.cross(way, (0, 0, 1))), np.array([0, 0, 1.])
        for i in range(7):
            a, w = i*2*pi/7+.2*s, pi/7*.92
            long, curl = rng.uniform(.8, 1.5), rng.uniform(.9, 2.3)
            rows = []
            for f in np.linspace(0, 1, 5):
                lean = curl*f
                rows.append([c+way*long*sin(lean+.0001)/max(curl, .3)*(1 if lean < 1.6 else .9)+(cos(a+q*(1-.85*f))*side+sin(a+q*(1-.85*f))*up)*(.35+long*(1-cos(lean))/curl) for q in np.linspace(-w, w, 4)])
            g = np.array(rows)
            b.sheet(g, 'iron')
            b.sheet(g[:, ::-1], 'iron', shade=.8)
    b.beam((0, 2, 3.1), (0, -2.5, 3.1), .27, 'iron', shade=.7)
    # Crust: under the hole it is thick, and it runs to -y.
    xs, ys = np.linspace(-6, 6, (73, 37, 19)[b.level]), np.linspace(-9, 2.5, (70, 35, 18)[b.level])
    x, y = np.meshgrid(xs, ys)
    n, m = wavy(41), wavy(42)
    far = np.hypot(x/(3.0+.28*np.clip(-y, 0, 9)), np.where(y > -1.6, (y+1.6)/2.6, (y+1.6)/6.6))+.45*(n(x/12, y/12)-.5)
    z = .34*np.clip(1-far, 0, 1)**.7*(.6+.8*m(x/6, y/6))-.01-.9*np.clip(far-1, 0, .3)
    grid, tone = np.stack([x, y, z], -1), .85+.3*m(x/9, y/9)
    for i in range(len(ys)-1):  # only where there is crust, so its edge is ragged
        for j in np.flatnonzero(np.maximum(z[i:i+2].max(0)[:-1], z[i:i+2].max(0)[1:]) > 0):
            b.sheet(grid[i:i+2, j:j+2], 'crust', shade=tone[i:i+2, j:j+2], normals=np.broadcast_to(unit((-.2*(n(j/9, i/9)-.5), -.2*(m(i/9, j/9)-.5), 1)), (2, 2, 3)))
    for _ in range(26):
        px, pz = rng.uniform(-2.6, 2.6), rng.uniform(.25, 1.1)
        b.at(px, -1.45+rng.normal(0, .3), 3.1-pz/2).lathe([(.012, -pz/2), (.05*pz+.02, pz/2)], 'crust', 6)
    b.at()
    # Crosses, a plaque and tins with flowers.
    for px, h, lean in ((-3.6, 1.15, .06), (-2.9, .95, -.08), (-2.3, 1.3, .03), (2.7, 1.05, -.05), (3.4, 1.2, .08)):
        b.beam((px, -5.6, -.2), (px+lean, -5.6, h), .07, 'wood')
        b.beam((px+lean*.7-.24, -5.64, h*.72), (px+lean*.7+.24, -5.64, h*.72), .07, 'wood')
        b.at(px+.18, -5.9, 0).lathe([(.06, 0), (.07, .16), (.02, .16)], 'bare', 10)
        b.at()
        for _ in range(9):
            tip = np.array([px+.18, -5.9, .15])+rng.normal(0, .07, 3)*(1, 1, .5)+(0, 0, .2)
            b.rod((px+.18, -5.9, .14), tip, .006, 'dark', 3)
            b.rocks([(*(tip-(0, 0, .01)), .06)], rng.choice(['red', 'yellow', 'lamp']))
    b.box((-.95, .95), (-5.95, -5.6), (-.2, .55), 'concrete')
    b.quads([(-.95, -5.95, .55), (.95, -5.95, .55), (.95, -5.6, .95), (-.95, -5.6, .95)], 'concrete')
    b.board('#4a4038|#cbbf9f|15 DE AGOSTO DE 2052|EL RÍO NO OLVIDA', (-.85, -5.94, .575), (.85, -5.94, .575), (-.85, -5.62, .925))
    return b


def adit():
    """The mouth of an old copper and silver mine: a stone front of 1868 in a slope of rubble, a bar gate, a track of 0.6 m and a cart."""
    b = Build(11)
    half, spring, rise = .95, 1.35, .95  # the opening is 1.9 m wide and 2.3 m high
    arch = [(-half, 0), *[(-half*cos(a), spring+rise*sin(a)) for a in np.linspace(0, pi, 15)], (half, 0)]
    front, thick = -.0, 1.0
    wide, high = 2.9, 3.9
    # The stone front, in strips from the opening out to the edge.
    outer = [(-wide, 0), *[(np.clip(-wide*1.5*cos(a), -wide, wide), min(high, spring+(high)*sin(a))) for a in np.linspace(0, pi, 15)], (wide, 0)]
    for (p, q), (r, s) in zip(zip(arch, arch[1:]), zip(outer, outer[1:])):
        b.quads([(p[0], front, p[1]), (r[0], front, r[1]), (s[0], front, s[1]), (q[0], front, q[1])][::-1], 'masonry')
        b.quads([(p[0], front, p[1]), (q[0], front, q[1]), (q[0], 7, q[1]), (p[0], 7, p[1])], 'rock', shade=.55)
    b.quads([(-half, 7, 0), (half, 7, 0), (half, 7, 2.4), (-half, 7, 2.4)], 'dark')
    b.box((-wide-.12, wide+.12), (front-.12, thick), (high, high+.28), 'masonry')
    for a, w in zip(np.linspace(0, pi, 12), np.linspace(0, pi, 12)[1:]):
        ring = [(-(half+g)*cos(v), spring+(rise+g)*sin(v)) for v, g in ((a+.015, 0), (w-.015, 0), (w-.015, .34), (a+.015, .34))]
        b.quads([(x, front-.13, z) for x, z in ring], 'concrete', shade=.9+.18*b.rng.random())
        b.quads([(ring[0][0], front-.13, ring[0][1]), (ring[0][0], .1, ring[0][1]), (ring[1][0], .1, ring[1][1]), (ring[1][0], front-.13, ring[1][1])], 'concrete', shade=.7)
        b.quads([(ring[3][0], front-.13, ring[3][1]), (ring[2][0], front-.13, ring[2][1]), (ring[2][0], .02, ring[2][1]), (ring[3][0], .02, ring[3][1])][::-1], 'concrete')
    b.board('#8f8678|#3a332c|SOCAVÓN|SAN ISIDRO|1868', (-.75, front-.05, 2.85), (.75, front-.05, 2.85), (-.75, front-.05, 3.65))
    # Gate: one leaf closed, the other open.
    def leaf(s, turn):
        b.at(s*half, .25, 0, turn=turn, size=(-s, 1, 1))
        for x in np.linspace(.04, .9, 7):
            b.rod((x, 0, .08), (x, 0, 1.35+rise*(1-((half-x)/half)**2)**.5-.05), .018, 'iron', 6)
        for z in (.15, .75, 1.35):
            b.beam((0, 0, z), (.93, 0, z), .05, 'iron')
        b.at()
    leaf(-1, 0)
    leaf(1, 1.9)
    # Slope behind and beside the front.
    n, m = wavy(51), wavy(52)
    xs, ys = np.linspace(-8, 8, 65), np.linspace(-3.5, 8, 47)
    x, y = np.meshgrid(xs, ys)
    z = np.clip((y-.2+.9*np.clip(abs(x)-wide, 0, 3)*.9)*.78, 0, None)
    z = z*(1+.25*(n(x/16, y/16)-.5))+.3*(m(x/8, y/8)-.5)*step(z, 0, 1)
    inside = (abs(x) < wide+.1) & (y < thick)
    z = np.where(inside, 0, z)
    z = np.where((abs(x) < wide) & (y >= thick) & (y < thick+2.5), np.maximum(z, high-.3+(y-thick)*.5), z)
    rows = np.searchsorted(ys, thick)
    grid = np.stack([x, y, z], -1)
    for lo, hi in ((0, np.searchsorted(xs, -wide)), (np.searchsorted(xs, wide), 64)):
        b.sheet(grid[:rows+1, lo:hi+1], 'slope', smooth=False)
    b.sheet(grid[rows:], 'slope', smooth=False)
    for s in (-1, 1):  # wing walls
        b.box(sorted((s*wide, s*(wide+.35))), (-1.6, thick), (-.2, 1.6), 'masonry')
        b.box(sorted((s*wide, s*(wide+.35))), (-.7, thick), (1.6, 2.9), 'masonry')
    # Yard, track and cart.
    b.sheet([[(u, v, .03*n(u/16, v/16)) for u in np.linspace(-wide, wide, 17)] for v in np.linspace(-6, 7, 30)], 'mud', shade=.95)
    for v in np.arange(-5.7, 6.5, .62):
        b.beam((-.52, v, .045), (.52, v, .045+b.rng.normal(0, .01)), .14, 'wood', .09)
    for u in (-.3, .3):
        b.beam((u, -6, .13), (u, 6.8, .13), .045, 'iron', .08)
    b.at(0, -3.2, 0, turn=.0)
    w, u = .405, .96
    b.box((-w*.7, w*.7), (-u*.85, u*.85), (.32, .42), 'iron')
    for y0, x0, y1, x1 in ((-u*.8, -w*.75, -u*.8, w*.75), (u*.8, w*.75, u*.8, -w*.75), (-u*.8, w*.75, u*.8, w*.75), (u*.8, -w*.75, -u*.8, -w*.75)):
        q = [(x0, y0, .45), (x1, y1, .45), (x1/.75, y1/.8, 1.12), (x0/.75, y0/.8, 1.12)]
        b.quads(q, 'blue')
        b.quads([(c[0]*.94, c[1]*.97, c[2]) for c in q[::-1]], 'bare')
    b.sheet([[(c*w*.9, v*u*.93, 1.02+.16*cos(c*1.4)*cos(v*1.4)+.05*m(c, v)) for c in np.linspace(-1, 1, 8)] for v in np.linspace(-1, 1, 12)], 'ore', smooth=False)
    for y in (-.5, .5):
        b.rod((-.36, y, .28), (.36, y, .28), .03, 'iron', 8)
    for y in (-.5, .5):
        for s in (-1, 1):
            b.at(s*.3, -3.2+y, .28+.02, roll=s*pi/2).lathe([(.15, -.04), (.17, 0), (.12, .05), (.02, .05)], 'iron', 14)
    b.at()
    rng = b.rng
    b.rocks([(rng.choice((-1, 1))*rng.uniform(3.2, 7.5), rng.uniform(-3, 3), .1, rng.uniform(.2, .8)) for _ in range(40)], 'slope')
    return b


FIRST = {'haul-truck': haul_truck, 'pit-bench': pit_bench, 'haul-road': haul_road, 'conveyor-gallery': conveyor_gallery, 'conveyor-trestle': conveyor_trestle,
         'ore-dome': ore_dome, 'pipe-rack': pipe_rack, 'pipe-rack-burst': pipe_burst, 'old-adit': adit}


# How much thicker the bars are that a large piece loses at a distance.
COARSE = {'truss-bridge': 4.1, 'viaduct-tower': 4.5, 'ship-loader': 2.8, 'old-works-shed': 2.8, 'company-block': 1.7, 'transfer-tower': 3.2, 'mesh-fence': .6, 'safety-signs': .45, 'apacheta': .3, 'mine-gate': .6, 'blast-drill': 2.3,
          'rope-shovel': 2.3, 'primary-crusher': 2.4, 'thickener': 2.3, 'ball-mill': 2.6, 'conveyor-trestle': 3.0, 'mill-shed': 2., 'ore-dome': 2.}


def pieces():
    import mine_old, mine_pit, mine_plant  # they borrow from this file
    return {**FIRST, **mine_pit.PIECES, **mine_plant.PIECES, **mine_old.PIECES}


def run(made, coarse):
    """Write the named pieces, or all of them, with their versions for a distance."""
    out, names = Path(sys.argv[1]), sys.argv[2:] or list(made)
    out.mkdir(parents=True, exist_ok=True)
    for name in names:
        last = 1e9
        for level in range(3):
            Build.level, Build.coarse = level, coarse.get(name, 1.)
            file = out/f"{name}{f'-lod{level}' if level else ''}.glb"
            count, size = save(file, name, made[name]())
            first = count if not level else first
            if count > .75*last or count < .12*first and first < 5000:  # no version that saves little, or that loses the shape
                file.unlink()
                continue
            last = count
            print(f'{file.name:28}{count:7} triangles  {size[0]:.1f} x {size[1]:.1f} x {size[2]:.1f} m  {file.stat().st_size/1e6:.1f} MB', flush=True)


if __name__ == '__main__':
    run(pieces(), COARSE)
