"""The edges of the city: airport, bus terminal, port, and the fields of sun and wind in the desert."""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, Build, painted, plain, rail, solid, wavy, window_on
import living  # noqa: F401  for its materials
from solid import unit

solid.MATERIALS.update(
    box_red=(solid.corrugated(800, '#8c3a30', '#a34a3c', 48, -1), 6, .8, 0), box_blue=(solid.corrugated(801, '#2f5578', '#3c6a92', 48, -1), 6, .8, 0), box_green=(solid.corrugated(802, '#3f6b4f', '#4f8060', 48, -1), 6, .8, 0),
    box_grey=(solid.corrugated(803, '#8a8d8c', '#a3a6a4', 48, -1), 6, .8, 0), box_orange=(solid.corrugated(804, '#b5622b', '#c97536', 48, -1), 6, .8, 0), crane=(painted(805, '#b8472f', .96, .2), 5, .7, 0),
    mirror=(plain(806, '#b9c9d3', .06), 3, .05, .95), receiver=(plain(807, '#fff6e0', 0), 2, .3, 0), turbine=(painted(808, '#d9dad5', .985, .1), 8, .5, 0), blade_red=(painted(809, '#b5352c', .98, .1), 4, .6, 0),
    tank_blue=(painted(810, '#3a67a8', .95, .2), 4, .7, 0), pipe_tan=(painted(811, '#b59c76', .94, .2), 3, .7, 0))
solid.GLOW['receiver'] = (22, 19, 14)


def terminal():
    """A bay of the airport hall, 12 m along x and 62 m deep: one white shell of roof, 18 m high, that dips to the street at -y, over a wall of glass that stands back in its shade."""
    b = Build(801)
    ys = np.linspace(-34, 28, 25)
    t = (ys+34)/62
    top = 5.5+13*np.sin(np.clip(t*1.08, 0, 1)*pi*.72)**.9-2.2*np.clip(t-.75, 0, 1)*4*.55
    thick = .5+1.1*np.sin(t*pi)
    xs = np.linspace(-6, 6, 7)
    up = np.array([[(x, y, z) for y, z in zip(ys, top)] for x in xs])
    low = np.array([[(x, y, z-d) for y, z, d in zip(ys, top, thick)] for x in xs])
    b.sheet(np.transpose(up, (1, 0, 2)), 'old_white')
    b.sheet(np.transpose(low, (1, 0, 2))[:, ::-1], 'ceiling')
    for k in (0, -1):
        g = np.array([low[:, k], up[:, k]])
        b.sheet(g if k == 0 else g[:, ::-1], 'old_white')
    at = lambda y: float(np.interp(y, ys, top-thick))
    for y, kind in ((-22., 'clear'), (22., 'clear')):
        h = at(y)
        s = -1 if y < 0 else 1
        for x0 in np.arange(-6, 6, 3.):
            for z0, z1 in zip(np.arange(.2, h, 3.2), [*np.arange(3.4, h, 3.2), h]):
                q = [(x0+.06, y, z0), (x0+2.94, y, z0), (x0+2.94, y, z1-.1), (x0+.06, y, z1-.1)]
                b.quads(q, kind)
                b.quads(q[::-1], kind)
            b.beam((x0, y, 0), (x0, y, h+.3), .16, 'clean', .35)
        for z in np.arange(3.3, h, 3.2):
            b.beam((-6, y, z), (6, y, z), .1, 'clean')
    b.box((-6, 6), (-25, 24), (-.3, .2), 'floor_tile')
    for y in (-12, 8):  # columns that open at the top
        h = at(y)
        b.pipe([(0, y, 0), (0, y, h*.55)], [.55, .42], 'clean', 20)
        for dx in (-1, 1):
            for dy in (-1, 1):
                b.pipe([(0, y, h*.52), (dx*2.0, y+dy*2.2, h*.8), (dx*4.6, y+dy*4.6, at(y+dy*4.6)+.2)], [.26, .2, .15], 'clean', 10)
    b.box((-4.5, 4.5), (-2.5, -1.3), (.2, 1.3), 'stall_sand')
    for i in range(4):
        b.box((-4.2+i*2.25, -2.6+i*2.25), (-.4, -.3), (1.9, 2.5), 'screen')
    b.box((-6, 6), (-.3, -.2), (1.85, 2.55), 'clean')
    b.board('#16292b|#e6c34a|LIMA 14:20     BOGOTÁ 15:05     SHANGHÁI 16:40', (-5.8, -.41, 2.6), (5.8, -.41, 2.6), (-5.8, -.41, 3.2))
    for x in (-3, 3):
        b.box((x-1.1, x+1.1), (-22.5, -21.9), (.2, 2.9), 'lit_pane')
    b.box((-6, 6), (-33, -25), (-.3, CURB), 'concrete')
    for x in (-4.5, -1.5, 1.5, 4.5):
        b.at(x, -31.6, CURB).lathe([(.14, 0), (.14, .95), (.01, 1.0)], 'yellow_line', 14)
    b.at()
    return b


def control_tower():
    """The control tower of the airport, 46 m high: a slim stem of raw concrete that opens like a flower, and a glass crown with an antenna."""
    b = Build(802)
    b.lathe([(4.5, -.3), (4.2, 1.5), (2.6, 6), (2.1, 18), (2.3, 30), (3.4, 35), (5.4, 38), (5.6, 38.6)], 'boards', 40)
    for a in np.linspace(0, 2*pi, 9)[:-1]:
        b.pipe([(4.3*cos(a), 4.3*sin(a), 0), (2.75*cos(a), 2.75*sin(a), 6), (2.25*cos(a), 2.25*sin(a), 18), (2.45*cos(a), 2.45*sin(a), 30), (5.5*cos(a), 5.5*sin(a), 38)], [.3, .22, .18, .18, .28], 'clean', 8)
    b.lathe([(5.9, 38.5), (5.9, 39.3), (5.2, 39.3)], 'clean', 40)
    b.lathe([(4.9, 39.3), (5.7, 42.6)], 'pane', 24)
    for a in np.linspace(0, 2*pi, 13)[:-1]:
        b.beam((4.95*cos(a), 4.95*sin(a), 39.3), (5.75*cos(a), 5.75*sin(a), 42.6), .12, 'clean')
    b.lathe([(5.2, 42.6), (6.2, 42.6), (6.2, 43.1), (1.2, 43.7), (1.2, 44.6), (.01, 44.7)], 'clean', 40)
    b.lathe([(6.21, 42.75), (6.21, 42.9)], 'cool', 40)
    b.pipe([(0, 0, 44.6), (0, 0, 49)], [.12, .04], 'galv', 8)
    b.at(0, 0, 49).lathe([(.12, 0), (.12, .3), (.01, .35)], 'red', 10)
    b.at(1.0, .6, 44.6, turn=.6).box((-1.2, 1.2), (-.12, .12), (.5, 1.0), 'clean')
    b.at()
    return b


def bus_terminal():
    """A bay of the bus terminal, 6 m along x and 22 m deep: folded concrete roof with black valleys, blue lattice beams, a snack kiosk, benches, and a bay for a coach at -y."""
    b = Build(803)
    zs = (6.4, 7.7, 6.4)
    for (x0, z0), (x1, z1) in (((-3, 6.3), (0, 7.8)), ((0, 7.8), (3, 6.3))):
        b.quads([(x0, -11, z0), (x1, -11, z1), (x1, 11, z1), (x0, 11, z0)], 'boards')
        b.quads([(x1, -11, z1-.22), (x0, -11, z0-.22), (x0, 11, z0-.22), (x1, 11, z1-.22)], 'boards', shade=.7)
        for y, s in ((-11, -1), (11, 1)):
            q = [(x0, y, z0-.22), (x1, y, z1-.22), (x1, y, z1), (x0, y, z0)]
            b.quads(q if s < 0 else q[::-1], 'boards')
    for x in (-3, 2.72):
        b.box((x, x+.28), (-11, 11), (6.28, 6.36), 'rubber', shade=1.3)
    for y in (-8.5, 8.5):
        for z in (5.4, 6.2):
            b.beam((-3, y, z), (3, y, z), .14, 'tank_blue')
        for i in range(6):
            b.beam((-3+i, y, 5.4 if i % 2 else 6.2), (-2+i, y, 6.2 if i % 2 else 5.4), .08, 'tank_blue')
        for x in (-3.0,):
            for dx, dy in ((-.3, -.3), (.3, -.3), (.3, .3), (-.3, .3)):
                b.beam((x+dx, y+dy, 0), (x+dx, y+dy, 5.4), .1, 'tank_blue')
            for z in np.arange(.5, 5.4, .8):
                b.beam((x-.3, y-.3, z), (x+.3, y-.3, z+.7), .05, 'tank_blue')
                b.beam((x-.3, y+.3, z+.7), (x+.3, y+.3, z), .05, 'tank_blue')
    b.box((-3, 3), (-6, 11), (-.3, .2), 'floor_tile')
    b.box((-3, 3), (-22, -6), (-.3, 0), 'pavers')
    b.box((-3.2, -2.5), (-16, -6), (-.3, .22), 'yellow_line')
    b.board('#cfa63a|#26231f|14|TACNA   MOQUEGUA', (-2.3, -8.75, 5.5), (2.3, -8.75, 5.5), (-2.3, -8.75, 6.3))
    b.box((-.9, 2.6), (3.0, 5.4), (.2, 2.9), 'stall_red')
    b.box((-.6, 2.3), (2.9, 3.05), (1.3, 2.4), 'dark')
    b.box((-.8, 2.5), (2.6, 3.0), (1.22, 1.3), 'galv')
    for i in range(14):
        b.box((-.6+i*.2, -.46+i*.2), (2.7, 2.85), (1.3, 1.3+b.rng.uniform(.1, .25)), ('fruit_red', 'fruit_yellow', 'tank_blue', 'clean')[i % 4])
    b.board('#9c5a48|#f3e7c4|SNACK EL VIAJERO', (-.85, 2.98, 2.45), (2.55, 2.98, 2.45), (-.85, 2.98, 2.85))
    for y in (-3.5, -1.8):
        for i in range(4):
            x = -2.2+i*.58
            b.box((x, x+.5), (y-.22, y+.22), (.62, .68), 'orange_paint')
            b.box((x, x+.5), (y+.2, y+.26), (.68, 1.15), 'orange_paint')
        b.beam((-2.2, y, .58), (0, y, .58), .07, 'galv')
        for x in (-2, -.2):
            b.beam((x, y, .2), (x, y, .58), .07, 'galv')
    for i, (x, k) in enumerate(((.8, 'blanket'), (1.3, 'tank_blue'), (1.1, 'card'))):
        b.box((x, x+.42), (-2.6-.2*i, -2.3-.2*i), (.2, .6+.1*i), k)
    return b


def crane():
    """A quay crane, 58 m high with its boom level: it takes containers from a ship at -y. In 2077 nobody sits in it. The quay is at z = 0 and the rails are 16 m apart."""
    b = Build(804)
    K = 'crane'
    for x in (-8, 8):
        for y in (0, 16):
            b.beam((x, y, 1.6), (x*.92, y, 32), 1.1, K, 1.3)
            b.box((x-2.6, x+2.6), (y-.5, y+.5), (.9, 1.9), K)
            for q in (-1.9, -.7, .7, 1.9):
                b.at(x+q, y, .45, tip=pi/2).lathe([(.01, -.18), (.45, -.18), (.45, .18), (.01, .18)], 'steel', 14)
            b.at()
        b.beam((x, 0, 13), (x, 16, 13), .9, K, 1.2)
        b.beam((x, 0, 13), (x*.94, 16, 31), .6, K)
        b.beam((x*.92, 0, 32), (x*.92, 16, 32), 1.0, K, 1.3)
    for y in (0, 16):
        b.beam((-7.6, y, 32), (7.6, y, 32), 1.0, K, 1.4)
        b.beam((-8, y, 13.2), (8, y, 13.2), .8, K, 1.1)
    for x in (-3.4, 3.4):
        b.beam((x, -46, 34), (x, 32, 34), .8, K, 1.6)
        b.beam((x*1.9, 0, 32.5), (x*.5, 1, 57), .8, K, 1.0)
        b.beam((x*1.9, 16, 32.5), (x*.5, 1, 57), .6, K)
        b.beam((x*.5, .5, 56.5), (x, -24, 35), .22, K)
        b.beam((x*.5, .5, 56.5), (x, -43, 35), .22, K)
        b.beam((x*.5, 1.5, 56.5), (x, 30, 35), .22, K)
    for y in np.arange(-44, 32, 6.):
        b.beam((-3.4, y, 34.4), (3.4, y, 34.4), .35, K)
    b.beam((-1.8, 1, 57), (1.8, 1, 57), .9, K)
    b.box((-4.2, 4.2), (19, 29), (35, 40), 'clean')
    b.box((-4.4, 4.4), (18.8, 29.2), (40, 40.3), 'zinc')
    b.box((-2.8, 2.8), (-22, -17.5), (32.1, 33.2), 'steel')
    b.box((-3.1, -1.7), (-17.4, -15.2), (29.6, 32.2), 'clean')
    b.box((-3.13, -1.67), (-17.43, -15.5), (30.2, 31.6), 'pane')
    for x in (-2.2, 2.2):
        for y in (-21, -18.5):
            b.rod((x, y, 32.2), (x*1.1, y, 15.2), .04, 'rubber', 4)
    b.box((-6.05, 6.05), (-20.9, -18.5), (14.6, 15.2), 'yellow_line')
    b.box((-6.05, 6.05), (-20.9, -18.5), (11.95, 14.55), 'box_blue')
    for x in (-6, 6):
        b.at(x, 1, 57.4).lathe([(.01, 0), (.01, .1)], 'red', 6)
    b.at(0, 1, 57.5).lathe([(.2, 0), (.2, .5), (.01, .55)], 'red', 10)
    b.at()
    b.board('#b8472f|#efe6d8|PUERTO DE LAS FLORES  3', (-4.23, 28.6, 36.6), (-4.23, 19.4, 36.6), (-4.23, 28.6, 38.4))
    return b


def containers():
    """A stack of containers, 12.2 m long and up to four high, in tired colours, one with its door open."""
    b = Build(805)
    rng = b.rng
    kinds = ('box_red', 'box_blue', 'box_green', 'box_grey', 'box_orange')
    for row in range(3):
        for k in range((4, 3, 2)[row]):
            y, z = -2.6+row*2.6, k*2.62
            kind = kinds[(row*2+k*3) % 5]
            d = rng.normal(0, .05)
            b.box((-6.1+d, 6.1+d), (y-1.2, y+1.2), (z+.08, z+2.55), kind, shade=rng.uniform(.85, 1.08))
            for x in (-6.1+d, 6.0+d):
                for yy in (y-1.22, y+1.1):
                    b.box((x, x+.12), (yy, yy+.12), (z, z+2.6), kind, shade=.8)
            for yy in (y-1.22, y+1.14):
                for zz in (z, z+2.5):
                    b.box((-6.1+d, 6.1+d), (yy, yy+.08), (zz, zz+.12), kind, shade=.8)
            for q in (-.9, -.35, .35, .9):
                b.beam((6.14+d, y+q, z+.15), (6.14+d, y+q, z+2.5), .04, 'galv')
    b.board('#2f5578|#d9d6cc|LITIO   FRÁGIL', (-2.6, -3.83, 1.2), (1.6, -3.83, 1.2), (-2.6, -3.83, 1.9))
    b.at(6.15, 2.6+1.15, 0, turn=.6).box((0, .06), (-1.15, 0), (.1, 2.5), 'box_grey')
    b.at()
    return b


def solar_row():
    """12 m of a solar field: panels tilted to the north on driven posts, dusty along their lower edge, with a cable tray. Leave 6 m to the next row."""
    b = Build(806)
    tilt = .36
    for i in range(10):
        x = -6+i*1.2
        for k in range(2):
            y0, y1 = (k-1)*2.3+.03, k*2.3-.03
            at = lambda x, v: (x, v*cos(tilt), 1.75+v*sin(tilt))
            q = [at(x+.03, y0), at(x+1.17, y0), at(x+1.17, y1), at(x+.03, y1)]
            if (i, k) == (7, 0):
                continue
            b.quads(q, 'solar', shade=b.rng.uniform(.85, 1.15))
            b.quads([tuple(np.array(p)-(0, 0, .04)) for p in q[::-1]], 'clean')
            for p, r in zip(q, q[1:]+q[:1]):
                b.beam(p, r, .035, 'galv')
            e = [at(x+.03, y0), at(x+1.17, y0), at(x+1.17, y0+.3), at(x+.03, y0+.3)]
            b.quads([tuple(np.array(p)+(0, 0, .006)) for p in e], 'dirt')
    for v in (-1.6, -.6, .6, 1.6):
        b.beam((-6, v*cos(tilt), 1.66+v*sin(tilt)), (6, v*cos(tilt), 1.66+v*sin(tilt)), .07, 'galv')
    for x in (-4.5, -1.5, 1.5, 4.5):
        b.beam((x, 0, -.3), (x, 0, 1.6), .12, 'galv')
        b.beam((x, -2.0*cos(tilt), 1.6-2.0*sin(tilt)), (x, 2.0*cos(tilt), 1.6+2.0*sin(tilt)), .09, 'galv')
    b.box((-6, 6), (.5, .7), (.35, .4), 'galv')
    return b


def heliostat():
    """A mirror of the solar tower, 12 x 11.6 m on one post, which sends the sun to the receiver. Turn each one by half of the way between the sun and the tower."""
    b = Build(807)
    b.pipe([(0, 0, -.3), (0, 0, 6.2)], .32, 'galv', 16)
    b.at(0, 0, 6.4, tip=-.55)
    b.pipe([(-5.6, .25, 0), (5.6, .25, 0)], .22, 'galv', 12)
    for x in np.linspace(-5.2, 5.2, 6):
        b.beam((x, .25, -5.3), (x, .25, 5.3), .1, 'galv', .25)
    for i in range(5):
        for j in range(7):
            x, z = -6+i*2.42, -5.8+j*1.67
            if (i, j) == (4, 1):
                continue
            b.quads([(x+.04, -.02, z+.04), (x+2.36, -.02, z+.04), (x+2.36, -.02, z+1.61), (x+.04, -.02, z+1.61)], 'mirror', shade=b.rng.uniform(.93, 1.05))
            b.quads([(x+2.36, .02, z+.04), (x+.04, .02, z+.04), (x+.04, .02, z+1.61), (x+2.36, .02, z+1.61)], 'clean')
    b.at()
    b.box((.35, .8), (-.2, .2), (1.2, 1.9), 'clean')
    return b


def solar_tower():
    """The solar tower in the desert, 250 m high: a pale shaft of concrete, and at its top the receiver, which shines so much that the whole city sees it by day."""
    b = Build(808)
    b.lathe([(13, -1), (11.5, 0), (9.6, 60), (8.6, 140), (8.3, 212)], 'boards', 48)
    for z in (70, 140, 205):
        b.lathe([(9.9-(z-70)*.008, z), (10.3-(z-70)*.008, z+.2), (10.3-(z-70)*.008, z+.8), (9.9-(z-70)*.008, z+1)], 'concrete', 48)
    b.lathe([(8.3, 212), (10.2, 214), (10.2, 217)], 'clean', 48)
    b.lathe([(9.3, 217), (9.3, 237)], 'receiver', 40)
    b.lathe([(9.4, 237), (10.2, 237.5), (10.2, 240), (7, 242), (7, 248), (.01, 248.5)], 'clean', 48)
    for a in (0, 2.1, 4.2):
        b.beam((6*cos(a), 6*sin(a), 248), (6*cos(a), 6*sin(a), 252), .3, 'galv')
    for z in (60, 130, 200):
        for a in np.linspace(0, 2*pi, 5)[:-1]:
            r = 9.9-(z-70)*.008
            b.at(r*cos(a), r*sin(a), z).lathe([(.35, 0), (.35, .8), (.01, .9)], 'red', 8)
    b.at()
    b.box((-16, 16), (-26, -10), (-.5, 9), 'render_white')
    b.box((-16.2, 16.2), (-26.2, -9.8), (9, 9.5), 'boards')
    for x in (-11, 0, 11):
        b.box((x-3, x+3), (-26.05, -26), (0, 5), 'zinc')
    for x in (-20, 20):
        b.at(x, 14, 0).lathe([(7.5, 0), (7.5, 11), (5, 13.2), (.01, 14)], 'clean', 36)
    b.at()
    b.pipe([(-12.5, 14, 9), (-9, 6, 12), (-7, 4, 20)], .7, 'zinc', 12)
    b.pipe([(12.5, 14, 9), (9, 6, 12), (7, 4, 20)], .7, 'zinc', 12)
    return b


def turbine():
    """A wind turbine with its hub at 79 m and a rotor of 82 m. Each blade has a red band that has faded to orange. Its wind comes from -y."""
    b = Build(809)
    b.at().lathe([(6.5, -.8), (6.2, .15), (2.4, .3)], 'concrete', 32)
    b.lathe([(2.05, .2), (1.95, 25), (1.6, 52), (1.25, 77.4)], 'turbine', 32)
    for z in (25, 52):
        b.lathe([(2.02-.013*z+.25, z-.12), (2.02-.013*z+.25, z+.12)], 'galv', 32)
    b.box((-.5, .5), (-2.16, -1.9), (.6, 2.9), 'galv')
    b.extrude([(-2.6, 77.3), (7.8, 77.5), (8.0, 80.4), (-2.2, 80.7)], -1.75, 1.75, 'turbine')
    b.box((-.6, .6), (6.2, 7.4), (80.5, 81.2), 'galv')
    hub = np.array([0, -4.1, 79.])
    b.at(*hub, tip=pi/2).lathe([(1.55, -1.5), (1.6, .2), (1.3, 1.3), (.6, 2.1), (.01, 2.3)], 'turbine', 28)
    b.at()
    for k in range(3):
        a = k*2*pi/3+.5
        out, flat = np.array([sin(a), 0, cos(a)]), np.array([cos(a), 0, -sin(a)])
        rows = []
        v = np.linspace(0, 1, 15)
        for t in v:
            r = 1.3+39.7*t
            wide = (1.0+2.6*np.exp(-((t-.2)/.17)**2)*.9+1.1*(1-t))*(1-.6*t) if t > .04 else .95
            twist = .32*(1-t)**2
            thick = wide*(.9 if t < .05 else .22*(1-.5*t))
            c, d = flat*cos(twist)+np.array([0, -sin(twist), 0]), np.array([0, -cos(twist), 0])-flat*sin(twist)
            ring = [(-.3, 0), (-.12, .5), (.25, .42), (.7, 0), (.25, -.3), (-.12, -.42), (-.3, 0)]
            rows.append([hub+out*r+c*wide*p+d*thick*q-np.array([0, .9*t*t, 0]) for p, q in ring])
        g = np.array(rows)
        lo, hi = 11, 13
        for i0, i1, kind in ((0, lo, 'turbine'), (lo, hi, 'blade_red'), (hi, 14, 'turbine')):
            part = g[i0:i1+1]
            b.sheet(part, kind, whole=True)
            b.sheet(part[:, ::-1], kind, whole=True)
    return b


def waterworks():
    """The water yard of the city, 26 x 16 m: a low round tank with a blue band, two black tanks, filters, pumps and pipes in three colours, and a tap where trucks fill up."""
    b = Build(810)
    b.box((-13, 13), (-8, 8), (-.3, .1), 'concrete')
    b.at(-5.5, .8, .1).lathe([(6, 0), (6, 4.2), (5.9, 4.3), (.01, 5.1)], 'clean', 44)
    b.lathe([(6.02, 2.9), (6.02, 3.7)], 'tank_blue', 44)
    b.lathe([(6.0, 4.2), (6.12, 4.25), (6.12, 4.4), (6.0, 4.4)], 'galv', 44)
    b.at()
    for z in np.arange(.5, 5.2, .3):
        b.beam((-5.7, -5.35, z), (-5.3, -5.35, z), .03, 'galv')
    for x in (-5.75, -5.25):
        b.beam((x, -5.35, .1), (x, -5.35, 5.4), .05, 'galv')
    for x in (4, 8):
        b.at(x, 4.6, .1).lathe([(1.5, 0), (1.55, 2.6), (.7, 3.3), (.45, 3.3), (.45, 3.5), (.01, 3.52)], 'rubber', 28)
        for z in (.6, 1.2, 1.8):
            b.lathe([(1.53, z), (1.6, z+.06), (1.53, z+.12)], 'rubber', 28)
    for i in range(4):
        x = 3+i*2.4
        b.at(x, 0, 1.5).lathe([(.01, -.75), (.5, -.65), (.85, -.35), (.85, .9), (.5, 1.25), (.01, 1.35)], 'tank_blue', 22)
        b.at()
        for a in (.5, 2.6, 4.7):
            b.beam((x+.7*cos(a), .7*sin(a), .1), (x+.7*cos(a), .7*sin(a), 1.3), .1, 'galv')
        b.pipe([(x, -.8, 2.2), (x, -1.5, 2.2), (x, -1.9, 1.8), (x, -1.9, 1.0)], .11, 'stall_green', 10)
        b.pipe([(x, -.6, .8), (x, -1.2, .7), (x, -2.7, .7)], .11, 'pipe_tan', 10)
        b.at(x, -1.9, 1.45).lathe([(.02, 0), (.2, 0), (.2, .03), (.02, .03)], 'red', 14)
        b.at()
    b.pipe([(1.6, -1.9, .9), (11.5, -1.9, .9)], .18, 'stall_green', 12)
    b.pipe([(.4, -2.7, .7), (11.5, -2.7, .7)], .18, 'pipe_tan', 12)
    b.pipe([(.4, .8, .6), (1.4, .8, .6), (1.4, -2.7, .7)], .18, 'pipe_tan', 12)
    for x in (2.6, 6.2, 9.8):
        for y in (-1.9, -2.7):
            b.box((x-.2, x+.2), (y-.2, y+.2), (.1, .6), 'concrete')
    for x in (4, 7):
        b.at(x, -5, .75, roll=pi/2).lathe([(.01, -.7), (.35, -.7), (.35, .5), (.5, .5), (.5, .85), (.01, .85)], 'tank_blue', 18)
        b.at().box((x-.9, x+1.0), (-5.4, -4.6), (.1, .35), 'concrete')
    b.pipe([(11.5, -1.9, .9), (12.3, -3, .9), (12.3, -5, .9), (12.3, -5, 4.0), (12.3, -7.4, 4.1), (12.3, -7.9, 3.6)], .14, 'tank_blue', 12)
    b.pipe([(12.3, -7.9, 3.6), (12.3, -7.95, 2.4), (12.1, -7.8, 1.6)], .09, 'rubber', 8)
    b.board('#c8c5ba|#3a67a8|AGUA DEL PUEBLO|NO ES DE LA MINA', (-7.9, -5.05-.2, 1.2), (-3.1, -5.05-.2, 1.2), (-7.9, -5.25, 2.6))
    for x in (-7.8, -3.2):
        b.beam((x, -5.2, .1), (x, -5.2, 2.6), .07, 'galv')
    rail(b, [(-13, -7.9, .1), (11, -7.9, .1)], 'rail_mint', 1.2, 2)
    return b


PIECES = {'airport-hall': terminal, 'control-tower': control_tower, 'bus-terminal': bus_terminal, 'quay-crane': crane, 'containers': containers, 'solar-row': solar_row, 'heliostat': heliostat, 'solar-tower': solar_tower,
          'wind-turbine': turbine, 'waterworks': waterworks}
COARSE.update({'airport-hall': 1.5, 'control-tower': 4.8, 'bus-terminal': .6, 'quay-crane': 2.5, 'containers': 1.3, 'heliostat': 1.5, 'solar-tower': 2, 'wind-turbine': 2, 'waterworks': 1.1, 'solar-row': .8})
