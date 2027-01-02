"""The fast bus line in the middle of an avenue: lane, kerb blocks, station, ramp and bus. The line runs along x."""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, Build, rail

DECK = .9  # the height of the platform and of the floor of the bus


def lane():
    """12 m of a bus lane, 3 m wide, of thick concrete slabs: two dark tracks of tyres, oil, and SOLO BUS in worn paint."""
    b, h = Build(111), .0
    for i in range(3):
        x = -6+i*4
        b.box((x+.012, x+3.988), (-1.5, 1.5), (-.25, h+b.rng.normal(0, .003)), 'concrete', shade=b.rng.uniform(.93, 1.04))
    for y in (-.95, .95):
        b.box((-6, 6), (y-.27, y+.27), (h, h+.008), 'track')
    for s in (-1, 1):
        b.box((-6, 6), sorted((s*1.36, s*1.46)), (h, h+.01), 'yellow_line')
    for k, text in ((-2.9, '#7d7a74|#d9d6cb|SOLO'), (.4, '#7d7a74|#d9d6cb|BUS')):
        b.board(text, (k, .62, h+.012), (k, -.62, h+.012), (k+2.6, .62, h+.012))
    b.box((3.9, 4.3), (-.2, .25), (h, h+.011), 'rubber')
    return b


def kerb():
    """6 m of the concrete lumps that keep cars out of the bus lane, yellow once, some of them broken."""
    b = Build(112)
    for i in range(6):
        x, lean = -2.5+i, b.rng.normal(0, .05)
        high = .24 if i != 3 else .13
        b.at(x, b.rng.normal(0, .02), 0, turn=lean)
        b.extrude([(-.15, 0), (.15, 0), (.11, high), (-.11, high)], -.36, .36, 'yellow_line' if i % 2 == 0 else 'concrete')
        b.at()
    b.rocks([(.55, .12, 0, .13), (.3, -.16, 0, .09), (.7, -.1, 0, .07)], 'concrete')
    return b


def frame(b, x):
    for s in (-1, 1):
        b.beam((x, s*1.9, DECK), (x, s*1.9, 4.0), .14, 'galv')
        b.beam((x, s*1.9, 3.3), (x, s*3.2, 4.25), .1, 'galv')
    b.beam((x, -3.3, 4.2), (x, 3.3, 4.2), .14, 'galv', .22)


def station():
    """6 m of a bus station, 5 m wide, in a strip of two modules. Ten of them make 60 m. Doors open to both lanes."""
    b = Build(113)
    b.box((-3, 3), (-2.5, 2.5), (-.3, DECK-.1), 'boards')
    b.box((-3, 3), (-2.5, 2.5), (DECK-.1, DECK), 'pavers')
    for s in (-1, 1):
        b.box((-3, 3), sorted((s*2.28, s*2.5)), (DECK, DECK+.012), 'yellow_line')
        b.box((-3, 3), sorted((s*2.5, s*2.58)), (DECK-.28, DECK-.06), 'rubber')
    for x in (-3, 0):
        frame(b, x)
    for s in (-1, 1):  # glass doors in the middle, louvres beside them
        y = s*2.15
        b.beam((-3, y, 3.25), (3, y, 3.25), .12, 'galv', .3)
        for x0 in (-1.25, .05):
            b.box((x0, x0+1.2), (y-.02, y+.02), (DECK+.1, 3.1), 'glass')
            for x in (x0, x0+1.2):
                b.box((x-.03, x+.03), (y-.035, y+.035), (DECK, 3.1), 'galv')
            b.box((x0, x0+1.2), (y-.035, y+.035), (DECK, DECK+.1), 'galv')
        for x0, x1 in ((-3, -1.35), (1.35, 3)):
            b.box((x0, x1), (y-.03, y+.03), (DECK, DECK+.55), 'teal')
            for z in np.arange(DECK+.68, 3.1, .17):
                b.at(0, y, z, tip=s*.6).box((x0, x1), (-.07, .07), (-.012, .012), 'galv')
            b.at()
    # A long roof that floats over the sides, with a clear strip.
    for s in (-1, 1):
        q = [(-3, s*3.7, 4.28), (3, s*3.7, 4.28), (3, s*.5, 4.62), (-3, s*.5, 4.62)]
        b.quads(q if s < 0 else q[::-1], 'zinc')
        b.quads([tuple(np.array(p)-(0, 0, .1)) for p in (q[::-1] if s < 0 else q)], 'ceiling')
        q = [(-3, s*3.7, 4.14), (3, s*3.7, 4.14), (3, s*3.7, 4.34), (-3, s*3.7, 4.34)]
        b.quads(q if s < 0 else q[::-1], 'teal')
    b.quads([(-3, -.5, 4.62), (3, -.5, 4.62), (3, .5, 4.62), (-3, .5, 4.62)], 'glass')
    b.quads([(-3, .5, 4.52), (3, .5, 4.52), (3, -.5, 4.52), (-3, -.5, 4.52)], 'line_light')
    b.box((-2.7, -1.6), (-.28, .28), (DECK+.4, DECK+.46), 'seat')
    b.box((-2.25, -2.05), (-.2, .2), (DECK, DECK+.4), 'galv')
    b.box((.6, 1.9), (-.05, .05), (3.35, 3.85), 'screen')
    b.board('#16292b|#e6c34a|T3  TERMINAL   2 MIN|A1  MERCADO   5 MIN', (.62, -.06, 3.38), (1.88, -.06, 3.38), (.62, -.06, 3.82))
    b.beam((1.25, 0, 3.85), (1.25, 0, 4.5), .05, 'galv')
    return b


def ramp():
    """The entrance of the bus station, 12 m long: a ramp of 10 percent, gates, a ticket booth and the name post. The station goes on +x."""
    b = Build(114)
    b.extrude([(-6, -.3), (3, -.3), (3, DECK), (-6, 0)], -1.5, 1.5, 'concrete', axis='y')
    b.box((3, 6), (-2.5, 2.5), (-.3, DECK-.1), 'boards')
    b.box((3, 6), (-2.5, 2.5), (DECK-.1, DECK), 'pavers')
    b.quads([(-6, -.15, .012), (3, -.15, DECK+.012), (3, .15, DECK+.012), (-6, .15, .012)], 'yellow_line')
    for s in (-1, 1):
        b.extrude([(-6, -.3), (3, -.3), (3, DECK+.25), (-6, .25)], *sorted((s*1.5, s*1.68)), 'boards', axis='y')
        for h in (.72, .97):
            b.beam((-6, s*1.59, h), (3, s*1.59, DECK+h), .05, 'galv')
        for x in np.linspace(-5.8, 2.8, 6):
            b.beam((x, s*1.59, .25+(x+6)*.1), (x, s*1.59, .97+(x+6)*.1), .05, 'galv')
        rail(b, [(3, s*1.6, DECK), (3, s*2.45, DECK), (6, s*2.45, DECK)], 'galv', 1.1, 1.5)
    for y in (-1.05, -.35, .35, 1.05):
        b.box((4.0, 5.1), (y-.1, y+.1), (DECK, DECK+1.0), 'galv')
        b.box((4.1, 4.25), (y-.08, y+.08), (DECK+1.0, DECK+1.05), 'green_lamp')
        b.beam((4.6, y+.1, DECK+.85), (4.6, y+.5, DECK+.85), .05, 'steel')
    b.box((3.1, 4.9), (1.5, 2.4), (DECK, DECK+2.3), 'teal')
    b.box((3.06, 3.1), (1.6, 2.3), (DECK+1.0, DECK+1.9), 'glass')
    b.box((-5.1, -4.3), (1.95, 2.2), (-.3, 4.6), 'boards')
    b.board('#948f85|#26231f|T|PLAZA|MERCADO', (-5.05, 1.94, 2.3), (-4.35, 1.94, 2.3), (-5.05, 1.94, 4.4))
    b.board('#948f85|#26231f|T|PLAZA|MERCADO', (-4.35, 2.21, 2.3), (-5.05, 2.21, 2.3), (-4.35, 2.21, 4.4))
    for x in (3.1, 5.9):
        for s in (-1, 1):
            b.beam((x, s*2.3, DECK), (x, s*2.3, 4.1), .12, 'galv')
    b.box((2.4, 6), (-3.4, 3.4), (4.15, 4.3), 'zinc')
    b.box((2.36, 2.42), (-3.4, 3.4), (4.1, 4.35), 'teal')
    return b


def bus():
    """A red electric bus with two bends, 27 m long, for the line. Floor at 0.9 m, doors on its left side. Its front looks to +x."""
    b = Build(115)
    half, low, high = 1.28, .38, 3.1
    parts = ((-13.5, -5.1), (-4.1, 3.3), (4.3, 13.5))
    for k, (x0, x1) in enumerate(parts):
        end = k == 2
        b.box((x0, x1), (-half, half), (low, 1.35), 'bus_red')
        b.box((x0, x1), (-half+.03, half-.03), (1.35, 2.5), 'glass')
        b.box((x0, x1), (-half, half), (2.5, high-.12), 'bus_red')
        b.box((x0+.12, x1-.12), (-half+.14, half-.14), (high-.12, high), 'bus_red')
        b.box((x0+.9, x1-1.2), (-.85, .85), (high, high+.26), 'white')
        for x in np.arange(x0+.05, x1, 1.45):
            for s in (-1, 1):
                b.box((x, x+.1), sorted((s*(half-.04), s*(half+.003))), (1.35, 2.5), 'rubber')
        for s in (-1, 1):
            b.box((x0, x1), sorted((s*half, s*(half+.012))), (1.0, 1.12), 'white')
        for d in (x0+1.6, (x0+x1)/2+.6) if not end else (x0+2.2, x0+5.4):  # doors on +y, towards a station on the left
            b.box((d, d+1.3), (half-.02, half+.02), (.75, 2.6), 'glass')
            for q in (d, d+.65, d+1.3):
                b.box((q-.03, q+.03), (half-.01, half+.035), (.7, 2.65), 'rubber')
        wheels = (x0+2.9,) if k < 2 else (x0+1.4, x1-2.6)
        for w in wheels:
            for s in (-1, 1):
                b.at().box((w-.62, w+.62), sorted((s*(half-.25), s*(half+.006))), (low, 1.08), 'rubber')
                b.at(w, s*(half-.14), .5, tip=-s*pi/2).lathe([(.3, -.14), (.5, -.14), (.5, .12), (.3, .14)], 'tyre', 20)
                b.lathe([(.3, .1), (.14, .05), (.1, .13), (.01, .13)], 'galv', 14)
            b.at()
    for x0, x1 in ((-5.1, -4.1), (3.3, 4.3)):  # bellows
        n = 8
        for i in range(n):
            d = .0 if i % 2 else .09
            a = x0+(x1-x0)*i/n
            b.box((a, a+(x1-x0)/n), (-half+.06+d, half-.06-d), (low+.1+d, high-.1-d), 'rubber')
    x = 13.5
    b.quads([(x, -half, low), (x, half, low), (x+.12, half-.06, 1.25), (x+.12, -half+.06, 1.25)], 'bus_red')
    b.quads([(x+.12, -half+.06, 1.25), (x+.12, half-.06, 1.25), (x-.1+.1, half-.1, 2.55), (x, -half+.1, 2.55)], 'glass')
    for s in (-1, 1):
        b.add([((x, s*half, low), (x+.12, s*(half-.06), 1.25), (x, s*half, 1.35))][::1] if s > 0 else [((x, s*half, low), (x, s*half, 1.35), (x+.12, s*(half-.06), 1.25))], 'bus_red')
        b.box((x+.02, x+.1), sorted((s*.75, s*1.12)), (.62, .84), 'lamp')
        b.beam((x-.1, s*half, 2.7), (x+.35, s*(half+.22), 2.55), .05, 'rubber')
        b.box((x+.28, x+.4), sorted((s*(half+.1), s*(half+.34))), (1.95, 2.5), 'rubber')
    b.board('#12100f|#f0b93a|T3 TERMINAL VIEJA', (x+.02, -.95, 2.6), (x+.02, .95, 2.6), (x+.02, -.95, 2.93))
    b.board('#a82f27|#efe9da|100% ELÉCTRICO', (-3.4, -half-.014, .5), (-.4, -half-.014, .5), (-3.4, -half-.014, .92))
    b.board('#a82f27|#efe9da|LAS FLORES SE MUEVE', (6.9, -half-.014, 2.55), (11.6, -half-.014, 2.55), (6.9, -half-.014, 2.92))
    b.box((-13.52, -13.48), (-.9, .9), (1.5, 2.4), 'glass')
    for s in (-1, 1):
        b.box((-13.53, -13.48), sorted((s*.95, s*1.15)), (1.0, 1.5), 'red', shade=1.2)
    return b


COARSE.update({'bus-station': 1.2})
PIECES = {'bus-lane': lane, 'bus-lane-kerb': kerb, 'bus-station': station, 'bus-station-ramp': ramp, 'metro-bus': bus}
