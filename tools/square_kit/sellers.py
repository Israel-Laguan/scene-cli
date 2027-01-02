"""Who sells on the square, what stops at its edge, and the nights of the fiesta. No people: only what they carry and sit on."""
from math import cos, pi, sin

import numpy as np

from old import (COARSE, CURB, Build, bucket, chair, cloth_sheet, flowers, gas, heap, horn, leaves, orbs, place, plain, rail, sack, sagging, sign, solid, stool, umbrella, unit, wavy)
import living
from base import slats

solid.MATERIALS.update(
    stripe_a=(slats(990, '#a8324a', 9), .9, .98, 0), stripe_b=(slats(991, '#2f6f8a', 7), .9, .98, 0), stripe_c=(slats(992, '#c98a2f', 11), .9, .98, 0), stripe_d=(slats(993, '#4f7a46', 8), .9, .98, 0),
    meat=(plain(994, '#6f3a26', .5, .3), .5, .6, 0), lime_fruit=(plain(995, '#8fa83f', .25), .5, .6, 0), canvas=(plain(996, '#b7ad98', .3, .3), 2, .95, 0), wool=(plain(997, '#a08c74', .3, .5), .6, .98, 0),
    bus_white=(solid.painted(998, '#cfccc0', .95, .2), 3, .45, 0), jeep_blue=(solid.painted(999, '#2f5f9a', .93, .25), 2.5, .5, 0), pickup_sand=(solid.painted(1000, '#a8966c', .94, .25), 3, .5, 0),
    cane=(slats(1001, '#b39a5c', 6), .5, .9, 0), head_lamp=(plain(1002, '#e8e4d4', 0), 1, .15, 0), tail=(plain(1003, '#a32018', 0), 1, .2, 0), light_red=(plain(1004, '#ff5a3a', 0), 1, .4, 0), light_gold=(plain(1005, '#ffd070', 0), 1, .4, 0), light_green=(plain(1006, '#6aff9a', 0), 1, .4, 0))
solid.GLOW.update(light_red=(3, .7, .35), light_gold=(3.2, 2.1, .8), light_green=(.5, 2.4, 1.), head_lamp=(.3, .28, .22))
CLOTHS = ('stripe_a', 'stripe_b', 'stripe_c', 'stripe_d', 'blanket')


def spread(b, x0, x1, y0, y1, kind, z=.02):
    """A sheet on the ground with soft folds, and stones on its corners."""
    n = wavy(int(b.rng.integers(40)))
    xs, ys = np.linspace(x0, x1, 13), np.linspace(y0, y1, 9)
    edge = lambda x, y: .05*n(x/2, y/2)
    x, y = np.meshgrid(xs, ys)
    g = np.stack([x+.08*(n(y/2, .3)-.5), y+.08*(n(x/2, .7)-.5), z+edge(x, y)], -1)
    b.sheet(g, kind)
    b.rocks([(x, y, z+.03, .16) for x in (x0+.06, x1-.06) for y in (y0+.06, y1-.06)], 'rock')


def bundle(b, x, y, z, r, kind, turn=0.):
    """A carrying cloth, tied at the top."""
    with place(b, x, y, z, turn, size=(1, .8, 1)):
        b.lathe([(r*.7, 0), (r, r*.5), (r*.85, r*1.1), (r*.25, r*1.45)], kind, 12)
        for a in (.4, 2.0, 3.6, 5.2):
            b.beam((0, 0, r*1.4), (r*.5*cos(a), r*.5*sin(a), r*1.75), .07, kind, .03)


def blanket():
    """One place of the Sunday market, 3 x 2.4 m: a blue sheet with stones on its corners, and heaps of maize, onions, potatoes, chillies, limes and cabbages. One heap is one price."""
    b = Build(1301)
    spread(b, -1.5, 1.5, -1.1, .7, 'tarp')
    spread(b, -1.2, -.3, .75, 1.35, 'stripe_a', .03)
    r = b.rng
    for (x, y), kind, s, n in zip(((-1.1, -.7), (-.45, -.72), (.25, -.7), (.95, -.68), (-1.05, .05), (-.35, .02), (.35, .05)), ('onion', 'orange_fruit', 'chilli', 'lime_fruit', 'potato', 'maize', 'onion'), (.045, .05, .028, .035, .045, .03, .045), (42, 34, 70, 50, 46, 70, 40)):
        heap(b, x, y, .05, .27, kind, n, s, .6)
    orbs(b, [(.98+.24*i, .05+.22*j, .16+.18*k) for i, j, k in ((0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (.5, .5, 1))], .14, 'lettuce', .85)
    leaves(b, [(1.1, .15, .2)], 90, .16, .2)
    sack(b, .5, 1.15, 0, .24, .55, 'cloth_a', 'potato')
    sack(b, 1.05, 1.2, 0, .25, .6, 'canvas', 'maize')
    bundle(b, -.95, 1.05, .05, .22, 'stripe_c')
    stool(b, 0, 1.1, 0, 'white_plastic')
    with place(b, .1, .5, .03):
        b.box((-.14, .14), (-.1, .1), (0, .03), 'galv')
        b.lathe([(.03, .03), (.03, .16), (.12, .18), (.12, .2), (.01, .2)], 'galv', 10)
    p = np.c_[r.uniform(-1.8, 1.8, 24), r.uniform(-1.6, -1.15, 24), np.full(24, .01)]
    orbs(b, p, .03, 'lettuce', .2)
    return b


def fish():
    """The place of a fish seller, 2.4 x 2 m: river fish on ice in tubs and on leaves, a board and a knife, a scale that hangs, and a dog's bowl."""
    b = Build(1302)
    spread(b, -1.2, 1.2, -.9, .6, 'tarp')
    def one(x, y, z, turn, long=.3):
        with place(b, x, y, z, turn):
            t = np.linspace(0, 2*pi, 7)
            rows = [[(u*long, w*long*cos(a), h*long*sin(a)) for a in t] for u, w, h in ((-.5, .03, .03), (-.3, .08, .14), (0, .1, .18), (.28, .05, .08), (.36, .02, .04))]
            b.sheet(rows, 'fish', whole=True)
            for s in (1, -1):
                b.add([((.34*long, 0, 0), (.52*long, 0, s*.14*long), (.44*long, 0, 0)), ((.44*long, 0, 0), (.52*long, 0, s*.14*long), (.34*long, 0, 0))], 'fish')
    for cx, k in ((-.75, 'blue_plastic'), (.0, 'white_plastic')):
        with place(b, cx, -.45, .03):
            b.lathe([(.26, 0), (.33, .2), (.31, .2), (.3, .14)], k, 18)
            b.lathe([(.3, .15), (.01, .17)], 'clear', 18)
            orbs(b, [(x, y, .15) for x, y in b.rng.uniform(-.2, .2, (40, 2))], .025, 'clean')
        for i in range(9):
            one(cx+b.rng.normal(0, .1), -.45+b.rng.normal(0, .09), .22+.018*i, b.rng.uniform(0, 6))
    leaves(b, [(.75, -.45, .06)], 60, .32, .17)
    for i in range(7):
        one(.55+.07*i, -.45+.03*(i % 2), .1, pi/2+b.rng.normal(0, .1), .36)
    with place(b, -.6, .25, .03):
        for x in (-.3, .3):
            b.box((x-.04, x+.04), (-.15, .15), (0, .22), 'crate')
        b.box((-.42, .42), (-.2, .2), (.22, .27), 'plywood')
        b.box((.05, .25), (-.02, .02), (.27, .28), 'galv')
        b.box((.25, .36), (-.018, .018), (.265, .295), 'old_plank')
    one(-.75, .22, .33, .3, .34)
    bucket(b, .35, .3, .03, 'galv', .16, .3, 'green_water')
    stool(b, -.55, .85, 0, 'red_plastic')
    for s in (-1, 1):
        b.beam((.95+s*.28, .5, 0), (.95, .55, 1.7), .035, 'old_plank')
    b.beam((.95, .9, 0), (.95, .55, 1.7), .035, 'old_plank')
    b.rod((.95, .52, 1.6), (.95, .5, 1.25), .006, 'galv', 3)
    b.at(.95, .48, 1.13, tip=pi/2).lathe([(.1, -.03), (.1, .03), (.01, .03)], 'clean', 16)
    b.at(.95, .5, .78).lathe([(.01, 0), (.15, .05), (.16, .07)], 'galv', 14)
    b.lathe([(.15, .065), (.01, .02)], 'galv', 14)
    b.at()
    for a in (0, 2.1, 4.2):
        b.rod((.95+.15*cos(a), .5+.15*sin(a), .84), (.95, .5, 1.04), .004, 'galv', 3)
    b.box((-.2, .3), (-.98, -.95), (.0, .3), 'card')
    b.board('#a5845a|#2a2622|PESCADO FRESCO|DE HOY', (-.2, -.985, .01), (.3, -.985, .01), (-.2, -.985, .29))
    return b


def grill():
    """A steel grill on two bicycle wheels, 1.5 m long, with coals, skewers and potatoes, sauces, a gas bottle for the lamp, and an umbrella."""
    b = Build(1303)
    b.box((-.5, .5), (-.3, .3), (.35, .82), 'blue')
    b.box((-.53, .53), (-.33, .33), (.8, .86), 'galv')
    b.box((-.48, .48), (-.28, .28), (.86, .9), 'iron')
    for s in (-1, 1):
        b.box((-.5, .5), sorted((s*.28, s*.31)), (.86, .98), 'iron')
        b.box(sorted((s*.48, s*.51)), (-.3, .3), (.86, .98), 'iron')
    orbs(b, np.c_[b.rng.uniform(-.44, .44, 90), b.rng.uniform(-.25, .25, 90), np.full(90, .91)], .03, 'coal', .8)
    orbs(b, np.c_[b.rng.uniform(-.44, .44, 70), b.rng.uniform(-.25, .25, 70), np.full(70, .92)], .032, 'rubber', .8)
    for y in np.linspace(-.27, .27, 10):
        b.rod((-.48, y, .985), (.48, y, .985), .005, 'galv', 3)
    for i in range(10):
        x = -.4+i*.075
        b.rod((x, -.42, 1.0), (x, .18, 1.0), .004, 'cane', 3)
        orbs(b, [(x, y, 1.01) for y in (-.17, -.1, -.03, .04)], .032, 'meat', .8)
        orbs(b, [(x, .11, 1.01)], .03, 'maize')
    for s in (-1, 1):
        b.box((s*.24-.2, s*.24+.2), (-.325, -.3), (.42, .76), 'blue', shade=.85)
        b.box((s*.05-.02, s*.05+.02), (-.35, -.32), (.55, .65), 'iron')
    for y in (-.34, .34):
        t = np.linspace(0, 2*pi, 21)
        b.pipe([(.38+.28*cos(a), y, .28+.28*sin(a)) for a in t], .02, 'rubber', 6)
        for a in t[::3]:
            b.rod((.38, y, .28), (.38+.27*cos(a), y, .28+.27*sin(a)), .004, 'galv', 3)
    b.rod((.38, -.36, .28), (.38, .36, .28), .015, 'iron', 5)
    for y in (-.25, .25):
        b.beam((-.44, y, .4), (-.48, y, 0), .04, 'iron')
        b.pipe([(-.5, y, .78), (-.85, y, .92)], .018, 'iron', 6)
    b.rod((-.85, -.25, .92), (-.85, .25, .92), .018, 'iron', 6)
    b.box((.5, .85), (-.3, .3), (.8, .83), 'plywood')
    for i, k in enumerate(('chilli', 'petal_b', 'lettuce', 'clean')):
        with place(b, .6+.07*i, .18-.03*i, .83):
            b.lathe([(.03, 0), (.032, .12), (.01, .17), (.005, .2)], k, 8)
    heap(b, .72, -.12, .83, .12, 'potato', 18, .03)
    gas(b, -.1, .6)
    bucket(b, .35, .62, 0, 'red_plastic')
    umbrella(b, -.45, .62, 0, 1.15, 2.3, ('red_plastic', 'petal_b'))
    b.beam((.45, .3, .9), (.45, .3, 1.75), .025, 'iron')
    orbs(b, [(.45, .24, 1.72)], .05, 'warm')
    b.board('#3d6682|#f2e6c4|ANTICUCHOS DOÑA PETA', (-.44, -.345, .44), (.44, -.345, .44), (-.44, -.345, .56)) if not b.level else None
    stool(b, -1.0, -.45, 0, 'red_plastic')
    stool(b, 1.2, -.35, 0, 'blue_plastic')
    return b


def food():
    """A table where people eat standing or on a bench, 2.4 x 2.6 m: covered pots, bread, a gas ring on a crate, plates in a bucket, and a patched cover on four poles."""
    b = Build(1304)
    for x in (-1.1, 1.1):
        for y in (-.55, 1.5):
            z = 2.05 if y < 0 else 2.35
            b.rod((x, y, 0), (x+b.rng.normal(0, .03), y, z+.05), .03, 'cane', 6)
    cloth_sheet(b, ((-1.35, -.95, 2.0), (1.35, -.9, 1.97), (1.25, 1.65, 2.4), (-1.25, 1.65, 2.36)), 'tarp', .2, .12)
    b.quads([(-.3, .0, 1.975), (.5, .0, 1.965), (.45, .7, 2.08), (-.3, .7, 2.09)], 'canvas')
    b.box((-1.0, 1.0), (-.3, .35), (.72, .77), 'old_plank')
    for x in (-.92, .92):
        for y in (-.24, .29):
            b.beam((x, y, 0), (x, y, .73), .06, 'old_plank')
    b.quads([(-1.02, -.31, .45), (1.02, -.31, .45), (1.02, -.31, .78), (-1.02, -.31, .78)], 'stripe_b')
    b.box((-1.02, 1.02), (-.31, .36), (.775, .782), 'stripe_b')
    for x, r, h, k in ((-.7, .2, .26, 'galv'), (-.22, .16, .2, 'galv'), (.72, .17, .3, 'clean')):
        with place(b, x, .05, .78):
            b.lathe([(r, 0), (r, h), (r*1.05, h), (r*.9, h+.04), (.03, h+.08), (.03, h+.12), (.01, h+.12)], k, 18)
    with place(b, .26, .05, .78):
        b.box((-.2, .2), (-.18, .18), (0, .06), 'crate')
        orbs(b, [(x, y, .09+.05*((i) % 2)) for i, (x, y) in enumerate((x, y) for x in np.linspace(-.14, .14, 4) for y in np.linspace(-.12, .12, 4))], .055, 'potato', .6)
    for i in range(5):
        b.at(-.45, -.18, .785+.012*i).lathe([(.05, 0), (.1, .02), (.095, .02)], 'white_plastic', 12)
    b.at()
    b.box((-.95, .95), (-.95, -.68), (.4, .44), 'old_plank')
    for x in (-.8, .8):
        b.box((x-.03, x+.03), (-.92, -.71), (0, .4), 'old_plank')
    b.box((-.9, -.4), (.8, 1.2), (0, .45), 'crate')
    with place(b, -.65, 1.0, .45):
        b.lathe([(.14, 0), (.14, .05), (.08, .05)], 'iron', 14)
        b.lathe([(.09, .055), (.07, .1), (.01, .07)], 'fire', 10)
        b.lathe([(.17, .1), (.21, .34), (.2, .34), (.19, .28), (.01, .28)], 'galv', 16)
    gas(b, .1, 1.1)
    bucket(b, .55, 1.0, 0, 'blue_plastic', .18, .32, 'green_water')
    bucket(b, .95, 1.05, 0, 'red_plastic', .17, .3)
    chair(b, .3, 1.55, 0, 0)
    b.rod((0, .3, 1.96), (0, .3, 1.85), .006, 'rubber', 3)
    orbs(b, [(0, .3, 1.8)], .05, 'warm')
    b.board('#d9d2bd|#8a2b25|CALDO  ·  CHICHARRÓN  ·  MATE', (-.85, -.95, 1.72), (.85, -.95, 1.72), (-.85, -.95, 1.95))
    b.quads([(.85, -.945, 1.72), (-.85, -.945, 1.72), (-.85, -.945, 1.95), (.85, -.945, 1.95)], 'canvas')
    return b


def parasol():
    """Juices under two umbrellas, 2.4 x 1.8 m: pyramids of oranges, a press, glasses, a box with ice and a battery that turns the blender."""
    b = Build(1305)
    b.box((-.9, .9), (-.35, .35), (.0, .88), 'green_steel')
    b.box((-.95, .95), (-.4, .4), (.88, .93), 'galv')
    for cx, k in ((-.6, 'orange_fruit'), (-.1, 'lime_fruit')):
        p = [(cx+(i-(4-l)/2)*.082, -.1+(j-(4-l)/2)*.082, .97+l*.06) for l in range(5) for i in range(5-l) for j in range(5-l)]
        orbs(b, p, .042, k)
    with place(b, .32, 0, .93):
        b.box((-.1, .1), (-.1, .1), (0, .14), 'clean')
        b.lathe([(.06, .14), (.085, .36), (.08, .36)], 'clear', 12)
        b.lathe([(.06, .15), (.075, .28), (.01, .28)], 'orange_fruit', 12)
    for i in range(6):
        b.at(.55+.1*(i % 3), -.15+.13*(i//3), .93).lathe([(.03, 0), (.036, .13), (.033, .13), (.03, .02)], 'clear', 10)
    b.at()
    b.board('#2f6a48|#f6e7b0|JUGOS  NARANJA  TUNA  LÚCUMA', (-.85, -.36, .35), (.85, -.36, .35), (-.85, -.36, .7))
    b.box((.55, 1.05), (.55, .95), (0, .42), 'clean')
    b.box((.53, 1.07), (.53, .97), (.42, .48), 'blue_plastic')
    b.box((-.3, .05), (.5, .75), (0, .26), 'rubber')
    b.box((-.25, 0), (.49, .5), (.14, .2), 'light_green')
    b.pipe([(-.1, .6, .26), (.05, .5, .6), (.3, .1, .95)], .01, 'rubber', 4)
    sack(b, -.75, .75, 0, .26, .6, 'cloth_d', 'orange_fruit')
    umbrella(b, -.55, .5, 0, 1.15, 2.35, ('orange_paint', 'white_plastic'))
    umbrella(b, .75, .6, 0, 1.0, 2.15, ('tarp', 'petal_b'), -.08)
    stool(b, .25, 1.0, 0, 'red_plastic')
    return b


def cloths():
    """A stall of cloth and wool, 3 x 2 m: blankets and ponchos hang up to its roof, hats stand on the table, and a tarp of another colour is tied to the neighbour."""
    b = Build(1306)
    for x in (-1.45, 1.45):
        for y, z in ((-.9, 2.15), (.9, 2.4)):
            b.beam((x, y, 0), (x, y, z), .05, 'galv')
    for y, z in ((-.9, 1.95), (.9, 2.24)):
        b.beam((-1.45, y, z), (1.45, y, z), .04, 'galv')
    cloth_sheet(b, ((-1.65, -1.35, 2.05), (1.65, -1.3, 2.02), (1.6, 1.0, 2.44), (-1.6, 1.0, 2.46)), 'petal_a', .16, .14)
    def hang(x0, x1, y, z0, z1, kind, axis='x'):
        u = np.linspace(0, 1, 7)
        f = lambda q, v: (x0+(x1-x0)*q, y+.03*sin(q*14+x0*9)*(1-v*.7), z0+(z1-z0)*v)
        g = np.array([[f(q, v) for q in u] for v in np.linspace(0, 1, 4)])
        if axis == 'y':
            g = np.stack([g[..., 1], g[..., 0], g[..., 2]], -1)
        b.sheet(g, kind)
        b.sheet(g[:, ::-1]+((0, .006, 0) if axis == 'x' else (.006, 0, 0)), kind)
        t = (x0+np.arange(0, x1-x0, .04))
        for i, q in enumerate(t if not b.level else ()):  # fringe
            p = (q, y, z0) if axis == 'x' else (y, q, z0)
            b.rod(p, (p[0], p[1], z0-.06), .004, 'cloth_a', 3)
    for i in range(5):
        hang(-1.4+i*.57, -.9+i*.57, .84, .75, 2.28, CLOTHS[i])
    for s in (-1, 1):
        for i in range(2):
            hang(-.75+i*.78, -.05+i*.78, s*1.42, .5+.1*i, 2.1, CLOTHS[(i+s+2) % 5], 'y')
    hang(-1.35, -.75, -.92, .95, 2.06, 'stripe_d')
    hang(.85, 1.35, -.92, 1.05, 2.05, 'stripe_c')
    b.box((-1.2, 1.2), (-.6, .15), (.68, .72), 'plywood')
    b.quads([(-1.22, -.61, .1), (1.22, -.61, .1), (1.22, -.61, .73), (-1.22, -.61, .73)], 'stripe_a')
    for i in range(4):
        for k in range(3+i % 2):
            b.box((-1.1+i*.36, -.8+i*.36), (-.5, -.1), (.72+k*.06, .775+k*.06), CLOTHS[(i*2+k) % 5])
    for i, k in enumerate(('wool', 'iron_black', 'cloth_a')):
        with place(b, .5+.27*i, -.35, .72):
            b.lathe([(.16, 0), (.16, .012), (.09, .02), (.085, .1), (.07, .13), (.01, .13)], k, 16)
    orbs(b, [(.45+.12*i, 0, .78) for i in range(6)], .06, 'wool')
    for i in range(4):
        sack(b, -.9+i*.6, .45, 0, .22, .42, ('canvas', 'cloth_b')[i % 2])
    sagging(b, (-1.45, -.9, 2.15), (-2.3, -1.6, 1.0), 'cloth_a', .008, .05)
    with place(b, -2.3, -1.6):
        bucket(b, 0, 0, 0, 'white_plastic', .15, .3, 'rubble')
        b.rod((0, 0, .2), (0, 0, 1.0), .02, 'galv', 5)
    return b


def tent():
    """A tent for beer, 3 x 3 m, with a pointed roof in faded red: tables and chairs of plastic, crates, and a line of small bulbs."""
    b = Build(1307)
    P = [(-1.5, -1.5), (1.5, -1.5), (1.5, 1.5), (-1.5, 1.5)]
    for x, y in P:
        b.beam((x, y, 0), (x, y, 2.3), .05, 'galv')
        bucket(b, x*1.08, y*1.08, 0, 'white_plastic', .12, .26, 'rubble')
    for i in range(4):
        p, q = np.array(P[i]), np.array(P[(i+1) % 4])
        kind = 'stall_red' if i % 2 == 0 else 'canvas'
        t = np.linspace(0, 1, 9)
        rows = []
        for v in np.linspace(0, .985, 6):
            z = 2.3+1.15*v**1.6
            rows.append([(*(p+(q-p)*u)*(1-v), z-.07*sin(pi*u)*(1-v)) for u in t])
        b.sheet(rows, kind)
        b.sheet(np.array(rows)[:, ::-1]-(0, 0, .01), kind, shade=.75)
        low = [[(*(p+(q-p)*u)*1.01, 2.3-.07*sin(pi*u)-d-(.07 if k % 2 and d else 0)) for k, u in enumerate(t)] for d in (.26, 0)]
        b.sheet(low, kind)
        b.sheet(np.array(low)[:, ::-1]*(.995, .995, 1), kind)
        pts = np.array([(*(p+(q-p)*u)*.98, 2.2-.18*sin(pi*u)) for u in np.linspace(0, 1, 9)])
        b.pipe(pts, .006, 'rubber', 3)
        orbs(b, pts[1:-1]-(0, 0, .05), .035, 'light_gold')
    for x, y, t in ((-.65, -.5, .2), (.65, .45, -.3)):
        with place(b, x, y, 0, t):
            b.box((-.38, .38), (-.38, .38), (.68, .71), 'red_plastic')
            for sx in (-1, 1):
                for sy in (-1, 1):
                    b.beam((sx*.3, sy*.3, .68), (sx*.35, sy*.35, 0), .05, 'red_plastic')
            for i in range(5):
                with place(b, *b.rng.uniform(-.28, .28, 2), .71):
                    b.lathe([(.033, 0), (.033, .15), (.014, .21), (.014, .27), (.01, .27)], 'tail' if i == 4 else 'glass_d' if i % 2 else 'wood', 8)
            chair(b, .05, .62, 0, .1)
            chair(b, 0, -.66, 0, pi+.2, 'white_plastic')
    for i, (x, z) in enumerate(((1.1, 0), (1.1, .3), (1.1, .6), (.72, 0))):
        with place(b, x, 1.2, z, .05*i):
            b.box((-.2, .2), (-.15, .15), (0, .27), ('petal_b', 'red_plastic', 'petal_b', 'blue_plastic')[i])
            b.box((-.17, .17), (-.12, .12), (.262, .275), 'dark')
    b.board('#8c3a30|#f4e3a2|CERVEZA PUQUINA', (-1.2, -1.53, 2.06), (1.2, -1.53, 2.06), (-1.2, -1.53, 2.2))
    return b


def wheel(b, x, y, r, w=.2, hub='galv', spokes=0):
    """A wheel that rolls along y, with its outside to the side of x."""
    s = 1 if x > 0 else -1
    with place(b, x, y, r, turn=pi/2, tip=pi/2 if s < 0 else -pi/2):
        if spokes:
            t = np.linspace(0, 2*pi, 25)
            b.pipe([((r-.02)*cos(a), (r-.02)*sin(a), 0) for a in t], .02, 'rubber', 6)
            for a in np.linspace(0, 2*pi, spokes+1)[:-1]:
                b.rod((0, 0, 0), ((r-.03)*cos(a), (r-.03)*sin(a), 0), .003, 'galv', 3)
            b.lathe([(.03, -.04), (.03, .04)], 'galv', 8)
            return
        b.lathe([(r*.6, -w/2), (r*.96, -w/2), (r, -w*.3), (r, w*.3), (r*.96, w/2), (r*.62, w/2)], 'rubber', 24)
        b.lathe([(r*.62, w*.5), (r*.56, w*.22), (r*.2, w*.3), (r*.18, w*.45), (.01, w*.45)], hub, 18)


def tricycle():
    """A tricycle for loads, 2.4 m long: a box of steel between two wheels in front, half a bicycle behind. Today it carries fruit crates, a mattress roll and a battery."""
    b = Build(1308)
    K = 'yellow'
    for x in (-.52, .52):
        wheel(b, x, -.62, .33, spokes=14)
    wheel(b, .001, .95, .33, spokes=14)
    b.rod((-.55, -.62, .33), (.55, -.62, .33), .014, 'iron', 6)
    for z in (.42, .8):
        for p, q in (((-.45, -1.1), (.45, -1.1)), ((.45, -1.1), (.45, -.12)), ((.45, -.12), (-.45, -.12)), ((-.45, -.12), (-.45, -1.1))):
            b.beam((*p, z), (*q, z), .035, K)
    for x in (-.45, 0, .45):
        for y in (-1.1, -.12):
            b.beam((x, y, .42), (x, y, .8), .03, K)
    for y in (-.77, -.45):
        for x in (-.45, .45):
            b.beam((x, y, .42), (x, y, .8), .03, K)
    b.box((-.44, .44), (-1.09, -.13), (.42, .45), 'plywood')
    for p, q, r in (((0, -.12, .5), (0, .45, .36), .022), ((0, -.12, .75), (0, .5, .5), .02), ((0, .45, .36), (0, .62, .95), .02), ((0, .45, .36), (0, .95, .33), .016), ((0, .58, .8), (0, .95, .33), .014)):
        b.rod(p, q, r, K, 8)
    with place(b, 0, .64, .96):
        b.extrude([(-.03, -.14), (.03, -.14), (.1, .12), (-.1, .12)], 0, .05, 'rubber', axis='z')
    b.pipe([(-.3, .1, 1.0), (-.28, -.1, 1.0), (.28, -.1, 1.0), (.3, .1, 1.0)], .016, 'galv', 6)
    for x in (-.28, .28):
        b.rod((x, -.1, 1.0), (x, -.13, .8), .014, 'galv', 5)
    with place(b, 0, .45, .36, turn=pi/2, tip=pi/2):
        b.lathe([(.1, -.01), (.1, .01), (.01, .01)], 'iron', 18)
    for i, k in enumerate(('orange_fruit', 'lime_fruit')):
        with place(b, -.22+i*.44, -.85, .45):
            b.box((-.2, .2), (-.2, .2), (0, .24), 'crate')
            heap(b, 0, 0, .22, .18, k, 30, .04, .3)
    with place(b, 0, -.35, .62, turn=pi/2, tip=pi/2):
        b.lathe([(.01, -.55), (.17, -.55), (.17, .55), (.01, .55)], 'stripe_b', 16)
    b.box((-.1, .1), (.15, .35), (.4, .58), 'rubber')
    b.board('#c9982c|#2a2622|FLETES', (-.4, -1.125, .5), (.4, -1.125, .5), (-.4, -1.125, .74))
    return b


def shoeshine():
    """The chair of a shoe shiner, with a small roof: a step for the feet, drawers with brushes, a stool, tins, and yesterday's paper."""
    b = Build(1309)
    K = 'door_red'
    b.box((-.38, .38), (-.1, .55), (0, .62), K)
    b.box((-.38, .38), (-.55, -.1), (0, .24), K)
    for x in (-.16, .16):
        b.box((x-.05, x+.05), (-.42, -.16), (.24, .36), 'iron_black')
        with place(b, x, -.3, .36, tip=-.35):
            b.box((-.045, .045), (-.14, .14), (0, .025), 'iron_black')
    b.box((-.32, .32), (-.06, .45), (.62, .72), 'stall_red')
    with place(b, 0, .47, .7, tip=-.15):
        b.box((-.34, .34), (-.02, .08), (0, .7), K)
        b.box((-.28, .28), (-.06, -.02), (.08, .6), 'stall_red')
    for s in (-1, 1):
        b.box(sorted((s*.32, s*.4)), (-.1, .5), (.92, .97), 'old_plank')
        b.beam((s*.36, -.07, .62), (s*.36, -.07, .92), .05, K)
        b.beam((s*.4, .55, 0), (s*.4, .55, 2.15), .05, K)
        b.beam((s*.4, -.5, 1.98), (s*.4, .58, 2.15), .04, K)
        b.beam((s*.4, .5, 1.6), (s*.4, -.3, 1.98), .03, K)
    b.quads([(-.5, -.65, 1.97), (.5, -.65, 1.97), (.5, .65, 2.2), (-.5, .65, 2.2)], 'blue_sheet')
    b.quads([(.5, -.65, 1.95), (-.5, -.65, 1.95), (-.5, .65, 2.18), (.5, .65, 2.18)], 'blue_sheet')
    b.box((-.33, .33), (-.12, -.1), (.3, .56), 'old_plank')
    b.box((-.04, .04), (-.15, -.12), (.42, .46), 'iron_black')
    b.board('#2b5688|#f2e6c4|LUSTRADOR  ·  DESDE 2049', (-.45, -.62, 2.02), (.45, -.62, 2.02), (-.45, -.62, 2.17))
    b.box((-.5, .5), (-.61, -.59), (2.0, 2.18), 'old_plank')
    with place(b, 0, -.95):
        b.box((-.17, .17), (-.13, .13), (.26, .3), 'old_plank')
        for s in (-1, 1):
            b.box(sorted((s*.11, s*.14)), (-.12, .12), (0, .27), 'old_plank')
    for i, k in enumerate(('iron_black', 'stall_red', 'wood', 'iron_black')):
        b.at(.5+.09*(i % 2), -.55+.1*(i//2), 0).lathe([(.04, 0), (.04, .03), (.01, .03)], k, 12)
    b.at()
    b.box((.42, .58), (-.25, -.19), (0, .04), 'old_plank')
    b.box((.42, .58), (-.25, -.19), (.04, .075), 'rubber')
    b.box((-.3, .05), (.05, .3), (.72, .735), 'white_plastic')
    bucket(b, -.58, -.4, 0, 'galv', .12, .22)
    return b


def balloons():
    """Sixty balloons in the colours of a fiesta, on a pole that stands in a bucket of stones, with windmills of paper."""
    b = Build(1310)
    bucket(b, 0, 0, 0, 'white_plastic', .2, .36, 'rubble')
    b.rod((0, 0, .1), (.05, 0, 2.1), .018, 'cane', 6)
    kinds = ('red_plastic', 'petal_b', 'blue_plastic', 'petal_a', 'lime_fruit', 'petal_d', 'orange_fruit', 'white_plastic')
    n = 64
    i = np.arange(n)+.5
    h, a = 1-2*i/n, pi*(1+5**.5)*i
    d = np.stack([np.sqrt(1-h*h)*np.cos(a), np.sqrt(1-h*h)*np.sin(a), h*1.1], 1)
    p = np.array([.05, 0, 2.55])+d*(.62+b.rng.normal(0, .06, n))[:, None]
    for k, kind in enumerate(kinds):
        orbs(b, p[k::8], .15, kind, 1.12)
    for q in p[::2]:
        b.rod(q, (.05, 0, 1.75), .002 if not b.level else .001, 'white_plastic', 3)
    for j, z in enumerate((.85, 1.1, 1.35)):  # paper windmills
        with place(b, .03, -.05, z, roll=.4*j):
            for t in range(4):
                with place(b, 0, 0, 0, roll=t*pi/2):
                    f = [(0, 0, 0), (.15, -.03, .02), (.13, 0, .13)]
                    b.add([f, f[::-1]], kinds[(t+j) % 8])
        b.rod((.03, 0, z), (.03, -.06, z), .006, 'cane', 4)
    with place(b, .55, .1):
        b.box((-.18, .18), (-.13, .13), (0, .34), 'stall_blue')
        b.box((-.19, .19), (-.14, .14), (.34, .37), 'plywood')
    return b


def loft(b, stations, kind, smooth=False, round_=.1):
    """A body of sheet metal through cross sections from front to back: (y, low, high, half width below, half width above)."""
    rows = []
    for y, z0, z1, w0, w1 in stations:
        r = min(round_, (z1-z0)*.45)
        half = [(w0-.06, z0), (w0, z0+.06), ((w0+w1)/2+.02, (z0+z1)/2), (w1, z1-r), (w1-r*.3, z1-r*.3), (w1-r, z1)]
        ring = half+[(0, z1+.015)]+[(-x, z) for x, z in half[::-1]]+[(0, z0), half[0]]
        rows.append([(x, y, z) for x, z in ring])
    rows = np.array(rows)
    b.sheet(np.transpose(rows, (1, 0, 2)), kind, smooth=smooth, whole=True)
    for e, f in ((rows[0], 1), (rows[-1], -1)):
        c = e.mean(0)
        b.add([(c, e[i], e[i+1])[::-f] for i in range(len(e)-1)], kind)


def arch_dark(b, x, y, r):
    """The dark opening over a wheel."""
    s = 1 if x > 0 else -1
    with place(b, x, y, r*.98, turn=pi/2, tip=pi/2 if s < 0 else -pi/2):
        b.lathe([(r*1.17, -.02), (r*1.17, .035), (.01, .035)], 'dark', 24)


def lights(b, x, y, z, r=.1, back=False):
    for s in (-1, 1):
        with place(b, s*x, y, z, tip=-pi/2 if back else pi/2):
            b.lathe([(r*1.15, -.05), (r*1.15, .03), (r, .03)], 'galv', 16)
            b.lathe([(r, .02), (.01, .045)], 'tail' if back else 'head_lamp', 16)


def minibus():
    """The minibus of every town, 5.9 m long: white with a red band, its route on the glass, a door that slides open, a roof rack with bundles, and a box of batteries where the exhaust was. Its nose looks to -y and its door is at -x."""
    b = Build(1311)
    K = 'bus_white'
    loft(b, ((-2.95, .42, .98, .78, .74), (-2.82, .36, 1.14, .9, .86), (-2.45, .32, 1.24, .96, .92), (2.75, .32, 1.24, .97, .95), (2.94, .38, 1.2, .93, .92)), K, round_=.06)
    loft(b, ((-2.42, 1.2, 1.26, .88, .8), (-1.72, 1.2, 1.98, .92, .76), (2.84, 1.2, 1.98, .92, .8)), 'glass', round_=.02)
    loft(b, ((-1.95, 1.9, 1.99, .78, .74), (-1.6, 1.9, 2.16, .8, .76), (2.6, 1.9, 2.18, .83, .79), (2.9, 1.9, 2.1, .81, .76)), K, round_=.12)
    for s in (-1, 1):
        b.beam((s*.89, -2.4, 1.2), (s*.79, -1.78, 1.95), .08, K)
        for y in (-1.25, .15, 1.5, 2.72):
            b.beam((s*.945, y, 1.2), (s*.83, y, 1.95), .12 if y < 2 else .22, K, .05)
        b.box(sorted((s*.965, s*.985)), (-2.4, 2.7), (.72, .92), 'bus_red')
        b.box(sorted((s*.965, s*.983)), (-2.4, 2.7), (.95, .99), 'blue_sign')
        b.box(sorted((s*.97, s*1.0)), (-1.2, -1.02), (1.02, 1.06), 'rubber')
        b.beam((s*.9, -1.9, 1.3), (s*1.1, -2.0, 1.42), .03, 'rubber')
        b.box(sorted((s*1.06, s*1.2)), (-2.03, -1.97), (1.28, 1.56), 'rubber')
    # The door stands open.
    b.box((-.97, -.9), (-1.15, .1), (.42, 1.9), 'dark')
    b.box((-1.06, -1.01), (.2, 1.42), (.44, 1.22), K)
    b.box((-1.065, -1.005), (.2, 1.42), (.72, .92), 'bus_red')
    b.box((-.99, -.93), (.25, 1.38), (1.24, 1.84), 'glass')
    b.box((-1.0, -.72), (-1.1, .05), (.36, .42), 'rubber')
    for y in (-.75, -.2):
        b.box((-.85, -.35), (y, y+.4), (.75, .85), 'stall_red')
    for y in (-1.95, 1.75):
        for s in (-1, 1):
            arch_dark(b, s*.945, y, .33)
            wheel(b, s*.89, y, .33)
    b.box((-.85, .85), (-3.05, -2.88), (.36, .56), 'rubber')
    b.box((-.85, .85), (2.9, 3.05), (.36, .56), 'rubber')
    b.box((-.48, .48), (-2.99, -2.9), (.68, .86), 'iron_black')
    lights(b, .64, -2.93, .78, .1)
    lights(b, .82, 2.96, .95, .07, True)
    b.box((-.25, .25), (-3.07, -3.05), (.4, .52), 'yellow_line')
    b.board('#d0a22a|#1a1a1a|LF·7·318', (-.24, -3.08, .405), (.24, -3.08, .405), (-.24, -3.08, .515))
    f = lambda z: -2.44+(z-1.24)*.94-.02
    b.board('#1f3d2c|#f6e7b0|PLAZA · MERCADO|PUENTE VIEJO', (-.75, f(1.3), 1.3), (.05, f(1.3), 1.3), (-.75, f(1.52), 1.52))
    b.board('#bfbcb0|#a82f27|DIOS ES MI COPILOTO', (-.6, -1.97, 2.0), (.6, -1.97, 2.0), (-.6, -1.76, 2.12))
    with place(b, .99, .7, 1.0, pi/2):
        b.board('#cfccc0|#2b5f9a|TRANSPORTES EL RÁPIDO', (-1.1, -.0, .04), (1.1, -.0, .04), (-1.1, -.0, .18))
    b.box((-.45, .45), (3.0, 3.25), (.55, .8), 'galv')
    for s in (-1, 1):
        b.beam((s*.68, -1.0, 2.34), (s*.68, 2.3, 2.34), .035, 'galv')
        for y in (-.9, .6, 2.2):
            b.beam((s*.68, y, 2.14), (s*.68, y, 2.34), .035, 'galv')
    for y in np.linspace(-1, 2.3, 7):
        b.beam((-.68, y, 2.28), (.68, y, 2.28), .03, 'galv')
    bundle(b, -.3, -.3, 2.3, .32, 'stripe_a')
    bundle(b, .33, .2, 2.3, .28, 'stripe_d')
    sack(b, -.3, .6, 2.3, .26, .5, 'canvas')
    b.box((-.5, .45), (1.1, 2.1), (2.3, 2.6), 'tarp')
    for y in (1.3, 1.85):
        b.pipe([(-.68, y, 2.34), (-.5, y, 2.62), (.45, y, 2.62), (.68, y, 2.34)], .01, 'cloth_a', 4)
    return b


def jeep():
    """An old jeep that carries people up the hills, 3.9 m long: flat fenders, round lamps, a grey cover on hoops, benches, a spare wheel, a step behind, and a small battery box. Its nose looks to -y."""
    b = Build(1312)
    K = 'jeep_blue'
    b.box((-.5, .5), (-1.75, -.45), (.62, 1.06), K)
    b.extrude([(-1.78, .9), (-.45, 1.0), (-.45, 1.12), (-1.72, 1.06)], -.48, .48, K)
    for i in range(7):
        b.box((-.3+i*.1-.025, -.3+i*.1+.025), (-1.79, -1.75), (.68, .98), 'dark')
    lights(b, .385, -1.77, .86, .085)
    for s in (-1, 1):
        x = sorted((s*.5, s*.82))
        b.box(x, (-1.8, -.75), (.84, .9), K)
        b.extrude([(-.75, .84), (-.5, .55), (-.5, .62), (-.75, .9)], *x, K)
        b.box(x, (-1.84, -1.78), (.7, .9), K)
        b.box(sorted((s*.74, s*.8)), (-.45, 1.9), (.5, 1.02), K)
        b.box(sorted((s*.5, s*.82)), (.6, 1.9), (.98, 1.04), K)
        for y in (-1.25, 1.2):
            if y > 0:
                arch_dark(b, s*.765, y, .38)
            wheel(b, s*.72, y, .38, .2, K)
        b.beam((s*.72, -.42, 1.05), (s*.68, -.3, 1.62), .05, K)
        b.box(sorted((s*.55, s*.74)), (.6, 1.85), (1.04, 1.1), 'pad')
        b.beam((s*.78, -.4, 1.2), (s*.98, -.45, 1.3), .025, 'iron_black')
        b.box(sorted((s*.92, s*1.06)), (-.47, -.43), (1.25, 1.42), 'iron_black')
    b.box((-.74, .74), (-.45, -.38), (.55, 1.12), K)
    b.box((-.74, .74), (-.45, 1.9), (.48, .54), 'iron')
    b.box((-.74, .74), (1.86, 1.92), (.5, .78), K)
    b.beam((-.68, -.3, 1.62), (.68, -.3, 1.62), .06, K)
    b.quads([(-.66, -.42, 1.12), (.66, -.42, 1.12), (.63, -.31, 1.6), (-.63, -.31, 1.6)], 'clear')
    b.quads([(.66, -.415, 1.12), (-.66, -.415, 1.12), (-.63, -.305, 1.6), (.63, -.305, 1.6)], 'clear')
    b.beam((0, -.43, 1.12), (0, -.31, 1.6), .03, K)
    for x in (-.35, .35):
        b.box((x-.22, x+.22), (.1, .5), (.72, .84), 'pad')
        with place(b, x, .5, .84, tip=-.15):
            b.box((-.22, .22), (0, .08), (0, .42), 'pad')
    with place(b, -.35, -.18, 1.12, tip=-.9):
        t = np.linspace(0, 2*pi, 17)
        b.pipe([(.18*cos(a), .18*sin(a), 0) for a in t], .014, 'iron_black', 5)
    ys = np.linspace(-.42, 1.98, 9)
    sec = [(-.8, 1.25), (-.79, 1.6), (-.68, 1.8), (-.35, 1.9), (0, 1.93), (.35, 1.9), (.68, 1.8), (.79, 1.6), (.8, 1.25)]
    g = np.array([[(x, y, z+(-.05*abs(sin((y+.42)/2.4*4*pi)) if z > 1.7 else 0)) for x, z in sec] for y in ys])
    b.sheet(g, 'canvas', whole=True)
    b.sheet(g[:, ::-1]-(0, 0, .012), 'canvas', shade=.6, whole=True)
    for y in (.65, 1.9):
        b.pipe([(x*.96, y, z-.05) for x, z in sec], .018, 'iron', 5)
        for s in (-1, 1):
            b.beam((s*.77, y, .95), (s*.77, y, 1.25), .035, 'iron')
    with place(b, .3, 1.96, 1.0, tip=-pi/2):
        b.lathe([(.01, -.02), (.2, 0), (.34, .02), (.37, .1), (.34, .18), (.22, .18), (.2, .1), (.01, .1)], 'rubber', 22)
    b.box((-.6, .1), (1.95, 2.15), (.36, .4), 'galv')
    for x in (-.55, .05):
        b.beam((x, 1.9, .55), (x, 2.05, .38), .03, 'galv')
    b.box((-.8, .8), (-1.95, -1.85), (.55, .67), 'iron_black')
    lights(b, .62, 1.93, .68, .05, True)
    b.box((.2, .48), (-1.3, -.7), (1.1, 1.2), 'galv')
    with place(b, .8, 1.15, 0, pi/2):
        b.board('#2f5f9a|#e9e2cf|CERRO ARRIBA', (-.6, -.012, .58), (.6, -.012, .58), (-.6, -.012, .8))
    bundle(b, .2, .9, 1.95, .26, 'stripe_c')
    return b


def pickup():
    """A pickup with a rack for people and loads, 5.3 m long: a long hood, two doors, steel pipes over the bed, a tarp rolled to one side, benches, maize and a goat's rope. Its nose looks to -y."""
    b = Build(1313)
    K = 'pickup_sand'
    loft(b, ((-2.65, .46, .82, .8, .76), (-2.5, .42, .98, .88, .84), (-1.15, .42, 1.08, .92, .88), (-.95, .42, 1.1, .92, .9), (.55, .42, 1.1, .92, .9)), K, round_=.07)
    loft(b, ((-1.2, 1.06, 1.12, .84, .76), (-.6, 1.06, 1.68, .87, .7), (.38, 1.06, 1.7, .87, .72), (.52, 1.06, 1.14, .87, .8)), 'glass', round_=.03)
    loft(b, ((-.72, 1.62, 1.68, .71, .66), (-.5, 1.62, 1.79, .73, .68), (.3, 1.62, 1.8, .74, .7), (.42, 1.62, 1.7, .74, .7)), K, round_=.08)
    for s in (-1, 1):
        b.beam((s*.85, -1.16, 1.08), (s*.72, -.64, 1.66), .07, K)
        b.beam((s*.89, .3, 1.08), (s*.75, .3, 1.68), .16, K, .05)
        for y in (-.98, .36):
            b.box(sorted((s*.915, s*.925)), (y-.01, y+.01), (.5, 1.08), 'dark')
        b.box(sorted((s*.92, s*.95)), (.12, .28), (.93, .97), 'galv')
        b.beam((s*.88, -.85, 1.14), (s*1.05, -.9, 1.22), .03, 'rubber')
        b.box(sorted((s*1.0, s*1.16)), (-.94, -.88), (1.14, 1.34), 'rubber')
        b.box(sorted((s*.86, s*.92)), (.6, 2.65), (.5, 1.06), K)
        b.box(sorted((s*.92, s*.935)), (-2.4, 2.6), (.78, .84), 'stall_red')
        for y in (-1.75, 1.6):
            arch_dark(b, s*.91, y, .36)
            wheel(b, s*.85, y, .36)
        b.beam((s*.89, .68, 1.06), (s*.89, .68, 2.05), .05, 'steel')
        b.beam((s*.89, 1.65, 1.06), (s*.89, 1.65, 2.05), .05, 'steel')
        b.beam((s*.89, 2.6, 1.06), (s*.89, 2.6, 2.05), .05, 'steel')
        for z in (1.35, 1.7, 2.05):
            b.beam((s*.89, .66, z), (s*.89, 2.62, z), .045, 'steel')
        b.box(sorted((s*.5, s*.86)), (.75, 2.5), (.82, .87), 'plywood')
    for y in (.68, 1.65, 2.6):
        b.beam((-.89, y, 2.05), (.89, y, 2.05), .045, 'steel')
    b.box((-.88, .88), (.6, 2.62), (.5, .56), 'rubber')
    b.box((-.9, .9), (.56, .62), (.5, 1.08), K)
    b.box((-.88, .88), (2.6, 2.66), (.5, .9), K)
    with place(b, -.72, 1.63, 2.2, turn=0, tip=pi/2):
        b.lathe([(.01, -1.0), (.12, -1.0), (.13, 1.0), (.01, 1.0)], 'tarp', 12)
    cloth_sheet(b, ((-.72, .66, 2.12), (.3, .7, 2.1), (.35, 2.6, 2.1), (-.72, 2.62, 2.12)), 'tarp', .1)
    sack(b, .05, 1.0, .56, .26, .6, 'canvas', 'maize')
    sack(b, -.1, 1.6, .56, .25, .55, 'cloth_a', 'potato')
    bundle(b, .1, 2.2, .56, .28, 'stripe_a')
    b.box((-.9, .9), (-2.78, -2.6), (.4, .6), 'steel')
    b.pipe([(-.6, -2.76, .6), (-.58, -2.78, .95), (.58, -2.78, .95), (.6, -2.76, .6)], .03, 'steel', 8)
    b.box((-.42, .42), (-2.68, -2.6), (.64, .8), 'iron_black')
    for s in (-1, 1):
        b.box(sorted((s*.47, s*.74)), (-2.68, -2.56), (.64, .79), 'head_lamp')
        b.box(sorted((s*.78, s*.9)), (2.64, 2.68), (.65, .95), 'tail')
    b.box((-.9, .9), (2.66, 2.78), (.4, .52), 'steel')
    b.board('#a8966c|#7c2420|COOPERATIVA SAN PEDRO', (.7, 2.672, .6), (-.7, 2.672, .6), (.7, 2.672, .84))
    f = lambda z: -1.19+(z-1.1)*.98-.03
    b.board('#b5352c|#f6e7b0|MINA NO · CAMPO SÍ', (-.5, f(1.52), 1.52), (.5, f(1.52), 1.52), (-.5, f(1.62), 1.62))
    sagging(b, (.89, 2.6, 1.7), (1.0, 2.75, .5), 'cane', .01, .05)
    return b


def castillo():
    """A tower of cane for the fireworks, 12 m high: four stages lashed to a pole, turning wheels with their tubes, paper, a crown on top, and four ropes. One wheel already burns."""
    b = Build(1314)
    b.beam((0, 0, 0), (0, 0, 11.6), .13, 'old_plank')
    r = (.95, .8, .65, .5, .4)
    for k in range(4):
        z0, z1 = .3+k*2.5, .3+(k+1)*2.5-.25
        P = [np.array([cos(a), sin(a)]) for a in np.arange(pi/4, 6.3, pi/2)]
        for i in range(4):
            p, q = P[i]*r[k], P[(i+1) % 4]*r[k]
            b.rod((*p, z0), (*p, z1), .025, 'cane', 5)
            for z in (z0, (z0+z1)/2, z1):
                b.rod((*p*1.05, z), (*q*1.05, z), .02, 'cane', 5)
            b.rod((*p, z0), (*q, z1), .014, 'cane', 4)
            b.rod((*p, z1), (0, 0, z1), .018, 'cane', 4)
        for s, turn in ((1, 0), (1, pi/2)):  # wheels on two sides
            R = .78-.1*k
            with place(b, 0, 0, (z0+z1)/2+.15, turn):
                with place(b, 0, -r[k]-.14, 0, tip=pi/2):
                    t = np.linspace(0, 2*pi, 17)
                    b.pipe([(R*cos(a), R*sin(a), 0) for a in t], .014, 'cane', 4)
                    for i, a in enumerate(t[:-1:2]):
                        b.rod((0, 0, 0), (R*cos(a), R*sin(a), 0), .01, 'cane', 4)
                        u = np.array([cos(a), sin(a), 0])
                        v = np.array([-sin(a), cos(a), 0])
                        b.rod(u*R-v*.13, u*R+v*.13, .032, ('petal_a', 'petal_b', 'blue_plastic', 'petal_c')[i % 4], 7)
                    b.rod((0, 0, -.14), (0, 0, .05), .02, 'iron', 5)
                    if k == 2 and turn == 0:
                        g = np.random.default_rng(3)
                        for i in range(150 if not b.level else 60):
                            a, q = g.uniform(0, 2*pi), g.uniform(.15, 1.0)
                            u, v = np.array([cos(a), sin(a), 0]), np.array([-sin(a), cos(a), 0])
                            p = u*(R+q*.55)+v*q*.75+(0, 0, g.normal(0, .08))
                            b.beam(p, p+(u*.5+v)*.09*(1.2-q), .012 if not b.level else .05, 'light_gold')
        for i in range(10):
            a = i*pi/5
            p = np.array([cos(a), sin(a), 0])*r[k]*1.02
            w = np.array([-sin(a), cos(a), 0])*.07
            z = np.array([0, 0, z1])
            f = [p-w+z-(0, 0, .28), p+w+z-(0, 0, .28), p+w+z, p-w+z]
            kind = ('petal_a', 'petal_c', 'petal_b', 'blue_plastic', 'lime_fruit')[i % 5]
            b.quads(f, kind)
            b.quads([x-p*.01 for x in f[::-1]], kind)
    with place(b, 0, 0, 10.9):
        t = np.linspace(0, 2*pi, 13)
        b.pipe([(.55*cos(a), .55*sin(a), 0) for a in t], .018, 'cane', 4)
        b.pipe([(.35*cos(a), .35*sin(a), .6) for a in t], .015, 'cane', 4)
        for a in t[:-1:2]:
            b.pipe([(.55*cos(a), .55*sin(a), 0), (.55*cos(a), .55*sin(a), .4), (.35*cos(a), .35*sin(a), .6), (0, 0, .95)], .014, 'cane', 4)
            b.rod((.55*cos(a), .55*sin(a), -.15), (.55*cos(a), .55*sin(a), .15), .035, 'petal_a', 7)
    for a in np.arange(.3, 6.3, pi/2):
        e = np.array([4.2*cos(a), 4.2*sin(a), 0])
        sagging(b, (0, 0, 10.2), e, 'cloth_a', .012, .1)
        b.beam(e+(0, 0, .25), e-(0, 0, .2), .05, 'iron')
        b.at(*e).lathe([(.16, 0), (.18, .25), (.01, .28)], 'canvas', 8)
        b.at()
    return b


def truss(b, p, q, w=.28, kind='galv'):
    """A square truss of aluminium between two points."""
    p, q = np.array(p, float), np.array(q, float)
    way = unit(q-p)
    u = unit(np.cross(way, (0, 0, 1) if abs(way[2]) < .9 else (1, 0, 0)))*w/2
    v = np.cross(way, u)
    c = [u+v, u-v, -u-v, -u+v]
    for d in c:
        b.rod(p+d, q+d, .022, kind, 6)
    n = max(2, round(np.linalg.norm(q-p)/.4))
    for i in range(n):
        a, e = p+(q-p)*i/n, p+(q-p)*(i+1)/n
        for j in range(4):
            b.rod(a+c[(j+i) % 4], e+c[(j+1+i) % 4] if i % 2 else e+c[(j-1+i) % 4], .01, kind, 4)


def stage():
    """A rented stage for the fiesta, 8 x 6 m: trusses, a black skirt, a roof of tarp, towers of loudspeakers, lamps in two colours, the painted name of the band, and rows of white chairs."""
    b = Build(1315)
    b.box((-4, 4), (-3, 3), (.94, 1.0), 'plywood')
    for y, s in ((-3, 1), (3, -1)):
        x = np.linspace(-4, 4, 49)
        g = np.array([[(u, y-s*.04*(i % 2), z) for i, u in enumerate(x)] for z in (0, .95)])
        b.sheet(g if s > 0 else g[:, ::-1], 'dark', whole=True)
    for s in (-1, 1):
        g = np.array([[(s*4.02, y, z) for y in (-3, 3)] for z in (0, .95)])
        b.sheet(g if s > 0 else g[:, ::-1], 'dark', whole=True)
    for x in (-3.85, 3.85):
        for y in (-2.85, 2.85):
            truss(b, (x, y, 0), (x, y, 5.4))
            b.box((x-.4, x+.4), (y-.4, y+.4), (-.02, .05), 'galv')
    for y in (-2.85, 2.85):
        truss(b, (-3.85, y, 5.4), (3.85, y, 5.4))
    for x in (-3.85, 3.85):
        truss(b, (x, -2.85, 5.4), (x, 2.85, 5.4))
    for s in (-1, 1):
        cloth_sheet(b, ((-4.3, -3.3, 5.6), (4.3, -3.3, 5.6), (4.3, 0, 6.7), (-4.3, 0, 6.7)) if s < 0 else ((-4.3, 0, 6.7), (4.3, 0, 6.7), (4.3, 3.2, 5.6), (-4.3, 3.2, 5.6)), 'canvas', .1)
    for s, x in ((-1, -4.0), (1, 4.0)):
        b.add([((x, -3.1, 5.6), (x, 3.1, 5.6), (x, 0, 6.65))[::s]], 'canvas')
        b.add([((x-.01*s, -3.1, 5.6), (x-.01*s, 3.1, 5.6), (x-.01*s, 0, 6.65))[::-s]], 'canvas')
    b.board('#3a1f4a|#f4c84a|LOS SONIDEROS DEL RÍO|FIESTA DE SAN PEDRO', (-3.6, 2.6, 1.3), (3.6, 2.6, 1.3), (-3.6, 2.6, 4.9))
    b.quads([(3.6, 2.62, 1.3), (-3.6, 2.62, 1.3), (-3.6, 2.62, 4.9), (3.6, 2.62, 4.9)], 'dark')
    for s in (-1, 1):
        for k in range(4):
            with place(b, s*4.95, -2.4, k*.86, turn=s*.12):
                b.box((-.55, .55), (-.4, .45), (0, .83), 'iron_black')
                for x in ((-.25, .25) if k > 1 else (0,)):
                    r = .2 if k > 1 else .34
                    with place(b, x, -.4, .41, tip=pi/2):
                        b.lathe([(r*1.1, 0), (r*1.1, .02), (r, .02), (r*.35, -.03), (.01, .01)], 'rubber', 18)
    for i, x in enumerate(np.linspace(-3.2, 3.2, 8)):
        with place(b, x, -2.85, 5.15, tip=.6):
            b.lathe([(.12, -.25), (.12, .05), (.1, .05)], 'iron_black', 12)
            b.lathe([(.11, -.245), (.01, -.245)][::-1], ('light_red', 'light_gold', 'light_green')[i % 3], 12)
    with place(b, 1.2, 1.3, 1.0):  # drums and keys
        with place(b, 0, 0, .33, tip=pi/2):
            b.lathe([(.01, -.2), (.3, -.2), (.3, .2), (.01, .2)], 'stall_red', 18)
        for x, z, r in ((-.3, .62, .15), (.28, .62, .17), (.6, .45, .2), (-.65, .5, .17)):
            with place(b, x, .05, z-.1):
                b.lathe([(r, 0), (r, .2), (.01, .2)], 'clean', 14)
                b.rod((0, 0, 0), (0, 0, -z+.1), .012, 'galv', 4)
        for x in (-.75, .7):
            with place(b, x, -.1, 1.05, tip=.2):
                b.lathe([(.22, 0), (.01, .03)], 'gold', 16)
            b.rod((x, -.1, 0), (x, -.1, 1.05), .01, 'galv', 4)
    with place(b, -1.6, .3, 1.0):
        b.box((-.6, .6), (-.18, .18), (.85, .95), 'iron_black')
        b.box((-.56, .56), (-.15, .0), (.95, .965), 'clean')
        for s in (-1, 1):
            b.beam((-.5, 0, .0 if s > 0 else .85), (.5, 0, .85 if s > 0 else 0), .03, 'iron_black')
    b.rod((0, -2.2, 1.0), (0, -2.2, 2.5), .013, 'galv', 5)
    orbs(b, [(0, -2.24, 2.55)], .05, 'iron_black')
    for k in range(3):
        b.box((-3.3, -2.3), (3.0+.3*(2-k), 3.3+.3*(2-k)), (0, .3*(k+1)), 'plywood')
    for j in range(3):
        for i in range(8):
            if (i, j) not in ((5, 0), (2, 2)):
                chair(b, -3+i*.8+b.rng.normal(0, .05), -5.2-j*1.0+b.rng.normal(0, .05), 0, pi+b.rng.normal(0, .12), 'white_plastic')
    return b


def ferris():
    """A Ferris wheel for children that comes on a truck, 7 m high: thick hand paint, ten seats that hang, bulbs, a motor with a belt, timber under its feet, and a small fence."""
    b = Build(1316)
    C, R = np.array([0, 0, 3.75]), 2.75
    for y in (-.75, .75):
        for s in (-1, 1):
            b.beam((s*1.7, y*1.5, .2), (0, y, 3.8), .11, 'bus_red')
            b.box((s*1.7-.35, s*1.7+.35), (y*1.5-.25, y*1.5+.25), (0, .2), 'old_plank')
        b.beam((-1.2, y*1.35, 1.35), (1.2, y*1.35, 1.35), .07, 'bus_red')
    for s in (-1, 1):
        b.beam((s*1.7, -1.1, .28), (s*1.7, 1.1, .28), .09, 'blue_sign')
    b.rod((0, -.95, 3.75), (0, .95, 3.75), .07, 'galv', 12)
    t = np.linspace(0, 2*pi, 11)+.2
    kinds = ('petal_b', 'blue_plastic', 'red_plastic', 'lime_fruit', 'orange_fruit')
    for y in (-.5, .5):
        for a, c in zip(t, t[1:]):
            p, q = C+R*np.array([cos(a), 0, sin(a)])+(0, y, 0), C+R*np.array([cos(c), 0, sin(c)])+(0, y, 0)
            b.beam(C+(0, y, 0), p, .06, 'kiosk_yellow')
            b.beam(p, q, .06, 'teal')
            m, n = C+(p-C-(0, y, 0))*.55+(0, y, 0), C+(q-C-(0, y, 0))*.55+(0, y, 0)
            b.beam(m, n, .04, 'teal')
            s = -1 if y < 0 else 1
            orbs(b, [C+(0, y+s*.06, 0)+(p-C-(0, y, 0))*k for k in (.3, .5, .7, .9)]+[(p+q)/2+(0, s*.06, 0)], .04, 'light_gold' if y < 0 else 'light_red')
        b.at(0, y+(.12 if y > 0 else -.12), 3.75, tip=pi/2).lathe([(.01, -.02), (.4, -.02), (.4, .02), (.01, .02)], 'bus_red', 20)
        b.at()
    for i, a in enumerate(t[:-1]):
        p = C+R*np.array([cos(a), 0, sin(a)])
        b.rod(p+(0, -.55, 0), p+(0, .55, 0), .025, 'galv', 6)
        k = kinds[i % 5]
        with place(b, *p, 0, 0, .05*sin(i*2)):
            for y in (-.42, .42):
                b.beam((-.2, y, -.75), (0, y, 0), .03, 'clean')
                b.beam((.2, y, -.75), (0, y, 0), .03, 'clean')
                b.box((-.3, .3), (y-.02, y+.02), (-.95, -.6), k)
            b.box((-.3, .3), (-.42, .42), (-.97, -.93), k)
            b.box((-.05, .28), (-.4, .4), (-.75, -.7), 'clean')
            b.box((.26, .3), (-.42, .42), (-.95, -.4), k)
            b.box((-.3, -.27), (-.42, .42), (-.95, -.62), k)
            b.beam((-.24, -.42, -.52), (-.24, .42, -.52), .03, 'galv')
    with place(b, 2.5, .8):
        b.box((-.4, .4), (-.3, .3), (0, .55), 'galv')
    b.at(2.3, .8, .75, tip=pi/2).lathe([(.2, -.3), (.2, .25), (.01, .25)], 'blue', 14)
    b.at()
    b.box((-.9, .9), (-2.0, -1.2), (.0, .3), 'plywood')
    for x0, x1 in ((-3, -1), (1, 3)):
        rail(b, [(x0, -1.9, 0), (x1, -1.9, 0)], 'kiosk_yellow', .95, .25)
    with place(b, -2.6, -2.5):
        b.box((-.45, .45), (-.4, .4), (0, 1.0), 'stall_red')
        for x in (-.4, .4):
            for y in (-.35, .35):
                b.beam((x, y, 1.0), (x, y, 2.0), .04, 'clean')
        b.box((-.55, .55), (-.5, .5), (2.0, 2.06), 'petal_b')
        b.board('#8c3a30|#f4e3a2|BOLETOS 2 SOLES', (-.4, -.41, .5), (.4, -.41, .5), (-.4, -.41, .8))
        orbs(b, [(0, 0, 1.9)], .05, 'warm')
    return b


PIECES = {'blanket-market': blanket, 'fish-blanket': fish, 'grill-cart': grill, 'food-table': food, 'umbrella-stall': parasol, 'cloth-stall': cloths, 'beer-tent': tent, 'cargo-tricycle': tricycle, 'shoeshine-chair': shoeshine,
          'balloon-seller': balloons, 'rack-pickup': pickup, 'old-jeep': jeep, 'minibus': minibus, 'fireworks-tower': castillo, 'fiesta-stage': stage, 'small-wheel': ferris}
COARSE.update({k: .4 for k in PIECES})
COARSE.update({'fireworks-tower': .25, 'fiesta-stage': .4, 'small-wheel': .5, 'minibus': .6, 'rack-pickup': .35, 'cargo-tricycle': .2, 'grill-cart': .2, 'shoeshine-chair': .3, 'old-jeep': .5})
