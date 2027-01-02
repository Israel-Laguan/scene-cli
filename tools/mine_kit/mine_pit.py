"""The pit, its roads, the machines and the waste. See pieces.py."""
from math import cos, pi, radians, sin

import numpy as np

from pieces import chassis, rail, road, wall, wavy
from solid import Build, rgb, step, unit


def corner():
    """An inner corner of the pit, a quarter turn. The foot of the face has a radius of 24 m. Shift it back and sideways by 14.4 m for the next step."""
    b = Build(12)

    def place(x, y, z):
        x, y, z = np.broadcast_arrays(x, y, z)
        a = (x+12)/24*pi/2
        r = 24+y
        return np.stack([-r*np.sin(a), r*np.cos(a), z], 1)
    wall(b, lambda *p: place(*p)[::1] if len(np.atleast_1d(p[0])) == 1 else place(-p[0], p[1], p[2]))
    return b


def rim():
    """12 m of the edge of the pit with a yellow rail, a viewpoint and a sign."""
    b, n = Build(13), wavy(61)
    b.land(np.linspace(-6, 6, 25), np.linspace(-5, 5, 21), lambda x, y: .12*(n(x/12, y/10)-.5)-np.clip(-y-3.2, 0, 2)**1.5*.9, 'dirt')
    rail(b, [(-6, -2.6, 0), (-1.6, -2.6, 0)], gap=1.5)
    rail(b, [(1.6, -2.6, 0), (6, -2.6, 0)], gap=1.5)
    b.box((-1.9, 1.9), (-4.4, -1.4), (.05, .16), 'steel')
    for x in (-1.8, 1.8):
        b.beam((x, -4.3, .1), (x, -2.2, -2.4), .14, 'yellow')
    rail(b, [(-1.85, -2.6, .16), (-1.85, -4.35, .16), (1.85, -4.35, .16), (1.85, -2.6, .16)], gap=1)
    for x in (2.6, 4.4):
        b.beam((x, .2, -.3), (x, .2, 2.5), .08, 'steel')
    b.board('#c9a53a|#1d1b18|TAJO ABIERTO|PROHIBIDO PASAR|SIN CASCO', (2.45, .14, 1.3), (4.55, .14, 1.3), (2.45, .14, 2.5))
    b.rocks([(b.rng.uniform(-5.8, 5.8), b.rng.uniform(-4, -2.9), -.1, b.rng.uniform(.15, .5)) for _ in range(20)], 'rock')
    return b


def rock_pile():
    """Blasted rock at the foot of a face, 12 x 9 m."""
    b, n, m = Build(14), wavy(62), wavy(63)
    height = lambda x, y: 3.6*np.clip(1-np.hypot(x/6, y/4.5)**1.3, -.05, 1)*(.75+.5*n(x/12, y/12))+.5*(m(x/6, y/6)-.5)*(np.hypot(x/6, y/4.5) < .9)-.05
    b.land(np.linspace(-6, 6, 33), np.linspace(-4.5, 4.5, 27), height, 'rubble', smooth=False)
    spots = []
    for _ in range(90):
        x, y = b.rng.normal(0, 2.4), b.rng.normal(0, 1.8)
        spots.append((x, y, float(height(np.float64(x), np.float64(y)))-.1, b.rng.uniform(.3, 1.7)*(1.1 if y < 0 else .8)))
    b.rocks(spots, 'rock')
    return b


def curve():
    """A quarter turn of the haul road with the berm outside. The middle of the road has a radius of 40 m. Its ends fit `haul-road`."""
    b = Build(15)

    def place(x, y, z):
        x, y, z = np.broadcast_arrays(x, y, z)
        a, r = (12-x)/24*pi/2, 40+y
        return np.stack([r*np.sin(pi/2-a), r*np.cos(pi/2-a), z], -1)
    road(b, place)
    return b


def trolley_pole():
    """A mast of the trolley line on the ramp, 11 m high, with 24 m of the two wires. Trucks draw power from it uphill."""
    b = Build(16)
    b.box((-.9, .9), (-.9, .9), (-.6, .5), 'concrete')
    b.pipe([(0, 0, .4), (0, 0, 10.8)], [.24, .15], 'steel', 12)
    for z, w in ((9.6, .2), (8.2, .1)):
        b.beam((0, 0, z), (0, -6.6, 9.9 if w > .15 else 9.75), w, 'steel')
    for y in (-4.2, -6.2):
        b.rod((0, y, 9.7), (0, y, 8.7), .05, 'dark', 8)
        b.pipe([(x, y, 8.7-.32*(1-(x/12)**2)*0-.35*(abs(x)/12)**2) for x in np.linspace(-12, 12, 13)], .035, 'bare', 6)
    b.box((-.45, .45), (-.62, -.24), (1.2, 2.4), 'blue')
    b.board('#c9a53a|#1d1b18|PELIGRO|ALTA TENSIÓN', (-.4, -.63, 1.5), (.4, -.63, 1.5), (-.4, -.63, 2.1))
    for z in (.6, 1.0):
        b.at(0, 0, z).lathe([(.25, 0), (.25, .2)], 'yellow', 12)
    b.at()
    return b


def small_wheel(b, x, y, r, w, s):
    b.at(x, y, r, roll=s*pi/2)
    b.lathe([(r*.55, -w/2), (r*.92, -w/2), (r, -w*.3), (r, w*.3), (r*.92, w/2), (r*.58, w/2)], 'tyre', 24)
    b.lathe([(r*.58, w*.42), (r*.5, w*.2), (r*.2, w*.25), (.01, w*.3)], 'white', 16)
    b.lathe([(.01, -w/2), (r*.56, -w/2)], 'dark', 12)
    b.at()


def pickup():
    """A red mine pickup with roll bar, tall whip with flag, lamp and a cone. 5.3 m long."""
    b = Build(17)
    half = .93
    for s in (-1, 1):
        for y in (-1.62, 1.55):
            small_wheel(b, s*.82, y, .39, .27, s)
    lower = [(-2.62, .55), (-2.6, .95), (-1.35, 1.1), (-.95, 1.12), (2.55, 1.12), (2.6, .6), (2.0, .5), (-2.1, .48)]
    for s in (-1, 1):  # sides with arches
        for y0, y1, lo in ((-2.6, -2.05, .5), (-2.05, -1.2, .84), (-1.2, 1.1, .42), (1.1, 1.98, .84), (1.98, 2.6, .5)):
            top = lambda y: np.interp(y, [-2.6, -1.3, 2.6], [.95, 1.12, 1.12])
            x = s*half
            q = [(x, y0, lo), (x, y1, lo), (x, y1, top(y1)), (x, y0, top(y0))]
            b.quads(q if s > 0 else q[::-1], 'red')
    b.quads([(-half, -2.6, .95), (half, -2.6, .95), (half, -1.3, 1.12), (-half, -1.3, 1.12)], 'red')
    b.quads([(-half, -2.6, .5), (half, -2.6, .5), (half, -2.6, .95), (-half, -2.6, .95)], 'red')
    b.quads([(half, 2.6, .5), (-half, 2.6, .5), (-half, 2.6, 1.12), (half, 2.6, 1.12)], 'red')
    b.box((-.85, .85), (-2.45, 2.45), (.42, .6), 'dark')
    b.box((-.95, .95), (-2.78, -2.6), (.42, .68), 'bare')
    b.box((-.6, .6), (-2.625, -2.6), (.7, .9), 'dark')
    for s in (-1, 1):
        b.box(sorted((s*.62, s*.88)), (-2.63, -2.6), (.72, .9), 'lamp')
        b.box(sorted((s*.8, s*.92)), (2.6, 2.63), (.75, 1.05), 'red', shade=1.2)
    cab = [(-1.25, 1.1), (-.55, 1.72), (.95, 1.76), (1.1, 1.1)]
    b.extrude(cab, -.84, .84, 'red')
    for s in (-1, 1):
        x = s*.847
        g = [(x, -.98, 1.16), (x, .9, 1.16), (x, .8, 1.66), (x, -.5, 1.64)]
        b.quads(g if s > 0 else g[::-1], 'glass')
        b.box(sorted((s*.84, s*.86)), (.1, .18), (1.14, 1.7), 'red')
        b.box(sorted((s*.93, s*1.12)), (-.95, -.82), (1.15, 1.35), 'dark')
    b.quads([(-.76, -1.19, 1.17), (.76, -1.19, 1.17), (.74, -.63, 1.67), (-.74, -.63, 1.67)], 'glass')
    b.box((-.82, .82), (1.15, 2.5), (1.125, 1.13), 'dark')
    for x in (-.8, .8):
        b.beam((x, 1.3, 1.1), (x, 1.3, 2.0), .07, 'dark')
        b.beam((x, 1.3, 1.95), (x, 2.2, 1.12), .06, 'dark')
    b.beam((-.84, 1.3, 2.0), (.84, 1.3, 2.0), .07, 'dark')
    b.at(0, 1.3, 2.03).lathe([(.1, 0), (.1, .12), (.02, .16)], 'orange', 12)
    b.at().pipe([(-.78, 2.35, 1.1), (-.79, 2.4, 2.6), (-.72, 2.5, 4.2)], .014, 'white', 5)
    b.quads([(-.72, 2.5, 3.8), (-.72, 2.98, 3.85), (-.7, 2.95, 4.15), (-.72, 2.5, 4.18)], 'red')
    b.quads([(-.72, 2.5, 3.8), (-.72, 2.98, 3.85), (-.7, 2.95, 4.15), (-.72, 2.5, 4.18)][::-1], 'red')
    b.at(.45, 1.9, 1.13).lathe([(.17, 0), (.17, .03), (.1, .04), (.03, .45), (.01, .45)], 'orange', 12)
    b.at()
    b.board('#b8b2a4|#8c2a22|ME-204', (.94, -.4, .7), (.94, .6, .7), (.94, -.4, .95))
    return b


def water_truck():
    """An old haul truck that waters the roads: a tank of 9 m on the same frame, with a spray bar behind."""
    b = Build(18)
    chassis(b)
    ring = [(-4.0, 4.1), (-4.3, 4.8), (-4.0, 6.5), (-3.0, 7.1), (3.0, 7.1), (4.0, 6.5), (4.3, 4.8), (4.0, 4.1)]
    b.extrude(ring, -2.5, 7.0, 'blue', axis='y')
    for y in np.linspace(-2.3, 6.8, 6):
        b.extrude([(x*1.025, 5.6+(z-5.6)*1.05) for x, z in ring], y-.1, y+.1, 'blue', axis='y')
    b.box((-1.3, 1.3), (-2.3, 6.5), (2.8, 4.1), 'steel')
    for y in (.5, 4.0):
        b.at(0, y, 7.05).lathe([(.55, 0), (.55, .25), (.65, .25), (.65, .33), (.01, .36)], 'steel', 18)
    b.at()
    rail(b, [(-2.6, -2.3, 7.1), (-2.6, 6.8, 7.1)], gap=2.3)
    rail(b, [(2.6, -2.3, 7.1), (2.6, 6.8, 7.1)], gap=2.3)
    b.rod((-4.2, 7.35, 2.6), (4.2, 7.35, 2.6), .16, 'steel', 12)
    for x in np.linspace(-3.8, 3.8, 6):
        b.extrude([(x-.2, 2.3), (x+.2, 2.3), (x+.08, 2.6), (x-.08, 2.6)], 7.3, 7.6, 'bare', axis='y')
    b.rod((0, 6.9, 4.2), (0, 7.35, 2.6), .2, 'steel', 12)
    b.board('#d2c9b4|#2d4a66|AGUA INDUSTRIAL|NO POTABLE', (4.5, .2, 5.0), (4.5, 4.2, 5.0), (4.2, .2, 6.3))
    return b


def tracks(b, x, length, high, wide):
    """A crawler track along y."""
    r = high/2
    half = length/2-r
    ring = [(half+r*sin(a), r-r*cos(a)) for a in np.linspace(0, pi, 7)]+[(-half-r*sin(a), r+r*cos(a)) for a in np.linspace(0, pi, 7)]
    b.extrude(ring, x-wide/2, x+wide/2, 'steel')
    for y in np.linspace(-half, half, 7):
        for s in (-1, 1):
            b.at(x+s*wide/2, y, r, roll=s*pi/2).lathe([(r*.5, 0), (r*.45, .06), (.01, .06)], 'bare', 12)
    b.at()
    for y in np.linspace(-half, half, 14):
        for z in (0, high):
            b.box((x-wide/2-.05, x+wide/2+.05), (y-.16, y+.16), (z-.04, z+.06), 'bare')


def shovel():
    """A rope shovel with one large bucket: 14.4 m wide, 14.7 m high without the boom. The bucket reaches to -y."""
    b = Build(19)
    for s in (-1, 1):
        tracks(b, s*3.6, 10.4, 2.1, 1.9)
    b.box((-2.8, 2.8), (-3.2, 3.2), (.8, 1.9), 'steel')
    b.tank(0, 0, 1.9, 2.5, 3.1, 'bare', 32)
    b.box((-5.6, 5.6), (-3.2, 8.6), (2.5, 3.1), 'steel')
    b.box((-4.3, 4.3), (-.5, 8.6), (3.1, 7.6), 'white')
    b.box((-4.5, 4.5), (-.7, 8.8), (7.6, 7.85), 'steel')
    b.box((-4.6, 4.6), (7.0, 9.2), (2.3, 4.2), 'yellow')
    for y in (1.2, 3.6, 6.0):
        for s in (-1, 1):
            b.box(sorted((s*4.3, s*4.36)), (y-.8, y+.8), (4.2, 6.6), 'steel')
            for z in np.linspace(4.4, 6.4, 7):
                b.box(sorted((s*4.36, s*4.42)), (y-.7, y+.7), (z, z+.08), 'dark')
    for x, y in ((-2.2, 2.5), (2.2, 2.5), (-2.2, 6.2), (2.2, 6.2)):
        b.tank(x, y, 7.85, 8.6, .8, 'steel', 16)
    b.box((2.2, 4.9), (-4.4, -1.2), (5.6, 8.6), 'yellow')
    b.box((2.1, 5.0), (-4.5, -1.1), (8.6, 8.75), 'yellow')
    b.box((2.4, 4.7), (-4.44, -4.4), (6.5, 8.3), 'glass')
    b.box((4.9, 4.94), (-4.1, -1.6), (6.6, 8.3), 'glass')
    b.box((2.4, 4.7), (-4.2, -1.4), (3.1, 5.6), 'steel')
    for s in (-1, 1):
        rail(b, [(s*5.5, -3.1, 3.1), (s*5.5, 8.5, 3.1)], gap=2)
        rail(b, [(s*4.4, -.6, 7.85), (s*4.4, 8.7, 7.85)], gap=2.3)
    foot, tip = np.array([0, -2.6, 3.2]), np.array([0, -14.2, 15.2])
    for s in (-1, 1):
        b.beam(foot+(s*1.9, 0, 0), tip+(s*.7, 0, 0), .55, 'yellow', .8)
    for t in np.linspace(.1, .9, 6):
        c = foot+(tip-foot)*t
        w = 1.9-1.2*t
        b.beam(c-(w, 0, 0), c+(w, 0, 0), .35, 'yellow')
    for s in (-1, 1):
        b.at(s*.45, *tip[1:], roll=pi/2).lathe([(.01, -.16), (1.3, -.16), (1.2, 0), (1.3, .16), (.01, .16)], 'steel', 24)
    b.at()
    gantry = np.array([0, 1.6, 14.7])
    for s in (-1, 1):
        b.beam((s*2.4, -.3, 7.6), gantry+(s*.9, 0, 0), .35, 'yellow')
        b.beam((s*2.4, 4.6, 7.6), gantry+(s*.9, 0, 0), .3, 'yellow')
        b.pipe([gantry+(s*.7, 0, 0), tip+(s*.8, .3, .6)], .07, 'dark', 6)
    b.beam(gantry-(1.1, 0, 0), gantry+(1.1, 0, 0), .4, 'yellow')
    bucket = np.array([0, -12.6, 2.9])
    pin = foot+(tip-foot)*.46
    for s in (-1, 1):
        b.beam(pin+(s*1.55, 2.2, 1.0), bucket+(s*1.55, .9, .9), .38, 'yellow', .7)
        b.pipe([tip+(s*.45, -1.2, .1), bucket+(s*.6, .2, 2.3)], .06, 'dark', 6)
    x, (y, z) = 2.0, bucket[1:]
    side = [(y+1.4, z-1.5), (y+1.5, z+1.4), (y-1.4, z+1.9), (y-1.9, z+.2), (y-1.3, z-1.3)]
    for s in (-1, 1):
        b.extrude(side, *sorted((s*x, s*(x-.22))), 'bare')
    b.box((-x, x), (y+1.2, y+1.5), (z-1.5, z+1.4), 'bare')
    b.box((-x, x), (y-1.3, y+1.5), (z-1.5, z-1.25), 'bare')
    b.beam((-x, y-1.7, z+.5), (x, y-1.7, z+.5), .3, 'bare', .5)
    for q in np.linspace(-1.7, 1.7, 6):
        b.extrude([(y-1.6, z-.0), (y-1.6, z+.5), (y-2.7, z+.0)], q-.16, q+.16, 'bare')
    b.board('#cfc8b6|#8c2a22|MINERA ESTRELLA|PALA 4', (-3.2, -.56, 5.2), (1.6, -.56, 5.2), (-3.2, -.56, 7.0))
    return b


def drill():
    """A blast-hole drill with its mast up: 7.2 x 14.7 m, 31 m high."""
    b = Build(20)
    for s in (-1, 1):
        tracks(b, s*2.5, 7.6, 1.7, 1.1)
    b.box((-3.3, 3.3), (-6.6, 7.6), (1.8, 2.5), 'yellow')
    b.box((-2.7, 2.7), (.8, 7.2), (2.5, 5.4), 'yellow')
    b.box((-2.9, 2.9), (.6, 7.4), (5.4, 5.55), 'steel')
    for s in (-1, 1):
        for z in np.linspace(3.0, 4.9, 9):
            b.box(sorted((s*2.7, s*2.76)), (2.0, 5.8), (z, z+.09), 'dark')
        rail(b, [(s*3.25, -6.5, 2.5), (s*3.25, .6, 2.5)], gap=1.8)
    b.box((1.1, 3.2), (-5.6, -3.2), (2.5, 5.0), 'yellow')
    b.box((1.25, 3.05), (-5.64, -5.6), (3.3, 4.7), 'glass')
    b.box((3.2, 3.24), (-5.4, -3.5), (3.3, 4.7), 'glass')
    for x, y in ((-2.9, -6.2), (2.9, -6.2), (-2.5, 7.0), (2.5, 7.0)):
        b.rod((x, y, .1), (x, y, 2.4), .17, 'bare', 10)
        b.tank(x, y, 0, .14, .5, 'steel', 14)
    low, high, w, cy = 1.6, 31.3, .75, -4.4
    for sx in (-1, 1):
        for sy in (-1, 1):
            b.beam((-.9+sx*w, cy+sy*w, low), (-.9+sx*w, cy+sy*w, high), .2, 'yellow')
    levels = np.linspace(low, high, 15)
    for i, (z, v) in enumerate(zip(levels, levels[1:])):
        for s in (-1, 1):
            t = 1 if i % 2 else -1
            b.beam((-.9-t*w, cy+s*w, z), (-.9+t*w, cy+s*w, v), .1, 'yellow')
            b.beam((-.9+s*w, cy-t*w, z), (-.9+s*w, cy+t*w, v), .1, 'yellow')
            b.beam((-.9-w, cy+s*w, v), (-.9+w, cy+s*w, v), .1, 'yellow')
            b.beam((-.9+s*w, cy-w, v), (-.9+s*w, cy+w, v), .1, 'yellow')
    b.box((-.9-w, -.9+w), (cy-w, cy+w), (high, high+.3), 'yellow')
    b.rod((-.9, cy, .05), (-.9, cy, 27), .16, 'bare', 12)
    b.box((-1.5, -.3), (cy-.5, cy+.5), (18, 20.4), 'steel')
    for s in (-1, 1):
        b.beam((-.9+s*w, cy+w, 14), (s*2, 1.2, 5.5), .16, 'yellow')
    b.at(-.9, cy, high+.3).lathe([(.12, 0), (.12, .3), (.02, .35)], 'green_lamp', 10)
    b.at(-.9, cy, 0).lathe([(1.5, 0), (.5, .55), (.3, .5), (.3, 0)], 'rubble', 18)
    b.at()
    return b


def dump_slope():
    """48 m of a waste dump, 40 m high at 36 degrees, with a flat top, an edge ridge and a colour streak for every load."""
    b, n, m = Build(21), wavy(71), wavy(72)
    run = 40/np.tan(radians(36))
    xs, s = np.linspace(-24, 24, 97), np.linspace(0, 1, 50)
    tones = np.array([rgb(c)/rgb('#96897a') for c in ('#9c9c9a', '#847c6e', '#b5a98c', '#a58a78', '#8f8f8c', '#9a9a86')])
    grid, shade = [], []
    for q in s:
        u = xs/48
        chute = (n(u*6, .2+.06*q)-.5)
        y = -run*(1-q)+1.6*chute*sin(pi*q)
        z = 40*q+.5*(m(u*6, q*3)-.5)*(1-q)*2+.0*xs
        z = z*(1-.04*np.exp(-q/.06))
        pick = np.clip(n(u*4, .7)*6, 0, 5.99).astype(int)
        grid.append(np.stack([xs, y, z], 1))
        shade.append(tones[pick]*(.9+.25*chute[:, None]+.1*(1-q)))
    b.sheet(grid, 'rubble', shade=np.array(shade), smooth=False)
    ridge = lambda x, y: 40+1.9*np.clip(1-abs(y-2.6)/2.6, 0, 1)*(.8+.4*n(x/48*6, .4))+.1*(m(x/48*4, y/12)-.5)*(y > 0)
    b.land(xs, np.linspace(0, 14, 19), ridge, 'dirt')
    b.rocks([(b.rng.uniform(-23, 23), -run-b.rng.exponential(2.0)+2.5, 0, b.rng.uniform(.5, 2.0)) for _ in range(70)], 'rock')
    return b


def tailings_dam():
    """48 m of a tailings dam, 20 m high: a rock face, a crest road, and the pale beach behind it with the pipe that fills it."""
    b, n, m = Build(22), wavy(73), wavy(74)
    xs = np.linspace(-24, 24, 65)
    face = lambda x, y: np.clip((y+50)/2.5, 0, 20)+.5*(n(x/48*4, y/48)-.5)*((y < -1) & (y > -50))
    b.land(xs, np.linspace(-50, 0, 41), face, 'rubble', smooth=False)
    b.land(xs, np.linspace(0, 8, 9), lambda x, y: 20+.06*(m(x/48*4, y/8)-.5)+.0*x, 'dirt', shade=lambda x, y: .95+.15*m(x/48*4, y/8))
    b.land(xs, np.linspace(8, 12, 6), lambda x, y: 20-(y-8)*.45, 'dirt')
    b.land(xs, np.linspace(12, 40, 24), lambda x, y: 18.2-(y-12)*.02-.12*np.maximum(0, np.sin(x/48*2*pi*6+2*n(x/48, y/60))-.7), 'tailings', shade=lambda x, y: .9+.15*n(x/48*2, y/40))
    b.pipe([(-24, 7.2, 20.45), (24, 7.2, 20.45)], .3, 'dark', 14, ends=False)
    for x in np.arange(-22, 24, 4):
        b.box((x-.35, x+.35), (6.95, 7.45), (19.9, 20.2), 'concrete')
        b.pipe([(x+1, 7.4, 20.45), (x+1, 8.4, 20.2), (x+1, 11.4, 18.9)], .09, 'dark', 8)
        b.land(np.linspace(x-.2, x+2.2, 7), np.linspace(11.2, 16, 7), lambda u, v: 18.26-(v-12)*.02+.16*np.clip(1-abs(u-x-1)/1.2, 0, 1)*np.clip((16-v)/4, 0, 1), 'tailings', shade=.72)
    for x in np.arange(-20, 24, 8):
        b.beam((x, .6, 20), (x, .6, 21), .12, 'white')
    return b


def tailings_beach():
    """A tile of 48 x 48 m of pale dry tailings with thin runnels. Put it behind the dam."""
    b, n, m = Build(23), wavy(75), wavy(76)
    run = lambda x, y: sum(np.exp(-((x-c-5*(n(y/48, c/48)-.5))/w)**2) for c, w in ((-15, .8), (-2, 1.2), (9, .6), (17, .9)))
    b.land(np.linspace(-24, 24, 81), np.linspace(-24, 24, 61), lambda x, y: -.14*run(x, y)+.05*(m(x/24, y/24)-.5)*(abs(x) < 23.9)*(abs(y) < 23.9), 'tailings', shade=lambda x, y: 1.02-.3*np.clip(run(x, y), 0, 1)+.1*(n(x/48, y/48)-.5))
    return b


def watch_mast():
    """A mast that watches a dam: solar panel, sensor box, siren, and a faded sign that says which way to run."""
    b = Build(24)
    b.box((-.35, .35), (-.35, .35), (-.4, .25), 'concrete')
    b.pipe([(0, 0, .2), (0, 0, 6.4)], .06, 'steel', 10)
    b.at(0, -.35, 4.6, tip=.7).box((-.6, .6), (-.4, .4), (0, .04), 'solar')
    b.at().beam((0, 0, 4.4), (0, -.35, 4.6), .05, 'steel')
    b.box((-.25, .25), (.08, .32), (1.5, 2.2), 'white')
    b.at(0, -.1, 6.2, tip=pi/2).lathe([(.05, 0), (.07, .2), (.24, .5), (.22, .5)], 'bare', 14)
    b.at(0, .1, 5.8, tip=-pi/2).lathe([(.05, 0), (.07, .2), (.24, .5), (.22, .5)], 'bare', 14)
    b.at(0, 0, 6.4).lathe([(.08, 0), (.08, .22), (.01, .24)], 'green_lamp', 10)
    b.at()
    b.board('#3f7d55|#e8e2d0|RUTA DE|EVACUACIÓN  →', (-.6, -.08, 2.4), (.6, -.08, 2.4), (-.6, -.08, 3.1))
    b.box((-.6, .6), (-.07, -.04), (2.4, 3.1), 'steel')
    return b


PIECES = {'pit-corner': corner, 'pit-rim': rim, 'rock-pile': rock_pile, 'haul-curve': curve, 'trolley-pole': trolley_pole, 'mine-pickup': pickup, 'water-truck': water_truck,
          'rope-shovel': shovel, 'blast-drill': drill, 'dump-slope': dump_slope, 'tailings-dam': tailings_dam, 'tailings-beach': tailings_beach, 'watch-mast': watch_mast}
