"""What the pieces of the new city share: the toolbox of the mining kit, and the materials of new public works."""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'mine_kit'))
from pieces import rail, run, wavy  # noqa: E402,F401
import solid  # noqa: E402
from solid import DUST, Build, blend, noise, painted, plain, rgb, step, tint  # noqa: E402,F401

M = 3.0  # the grid of the first kit
CURB = .15
COARSE = {}


def boards(seed):
    """Raw concrete with the marks of its timber boards, tie holes, and dark streaks that rain has left."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        row = np.floor(y*24).astype(int)
        line = 1-step(np.minimum(np.mod(y*24, 1), 1-np.mod(y*24, 1)), .03, .1)
        joint = 1-step(abs(np.mod(x+rng.uniform(0, 1, 24)[row], 1)-.5), .0008, .003)
        tone, cloud, grain = rng.uniform(.9, 1.07, 24)[row], noise(rng, 1024, 1.5, 1, 30), noise(rng, 1024, .6, 10, 400, 6, 1)
        streak = noise(rng, 1024, 1., 4, 200, 1, 14)
        u, v = np.mod(x*4+.5, 1)-.5, np.mod(y*4+.5, 1)-.5
        hole = 1-step(np.hypot(u, v), .03, .045)
        colour = blend(np.broadcast_to(rgb('#948f85'), (1024, 1024, 3)), rgb('#b4afa4'), .6*cloud+.4*grain)
        colour = tint(colour, tone*(1-.1*line)*(1-.16*joint)*(1-.55*hole)*(1-.34*step(streak, .68, 1)))
        return colour, .35-.12*line-.12*joint-.3*hole+.12*grain
    return make


def galvanised(seed):
    def make():
        rng = np.random.default_rng(seed)
        which, *_ = solid.cells(rng, 1500, 512)
        flake, cloud = rng.uniform(.93, 1.06, 1500)[which], noise(rng, 512, 1.4, 1, 40)
        colour = tint(np.broadcast_to(rgb('#8d9091'), (512, 512, 3)), flake*(.9+.16*cloud))
        rust = step(noise(rng, 512, 1., 4, 120, 1, 12), .94, 1)
        return blend(colour, rgb('#7c5a44'), .5*rust), .05*flake
    return make


def holes(seed, colour):
    """Painted sheet with round holes, seen from a little way off."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        odd = np.floor(y*32) % 2*.5
        hole = 1-step(np.hypot(np.mod(x*32+odd, 1)-.5, np.mod(y*32, 1)-.5), .26, .32)
        base = painted(seed, colour, .95, .22)()[0]
        seam = 1-step(np.minimum(x, 1-x), .002, .005)
        return tint(base, (1-.72*hole)*(1-.5*seam)), .5-.5*hole
    return make


def bricks(seed, low, high):
    """Paving of small clay bricks, laid in pairs."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        i, j = np.floor(x*8).astype(int), np.floor(y*8).astype(int)
        u, v = np.mod(x*8, 1), np.mod(y*8, 1)
        turn = (i+j) % 2 == 0
        a, b = np.where(turn, u, v), np.where(turn, v, u)
        half = (b > .5).astype(int)
        edge = np.minimum(np.minimum(a, 1-a), np.minimum(np.mod(b*2, 1), 1-np.mod(b*2, 1))/2)
        tone = rng.uniform(0, 1, (8, 8, 2))[j, i, half]
        gap = 1-step(edge, .015, .05)
        colour = blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .65*tone+.35*noise(rng, 1024, 1.3, 1, 60))
        return blend(tint(colour, .92+.14*noise(rng, 1024, .5, 30, 500)), rgb('#5d554c'), .75*gap), .5-.5*gap
    return make


def slats(seed, colour, count=12):
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        gap = 1-step(np.minimum(np.mod(x*count, 1), 1-np.mod(x*count, 1)), .04, .09)
        tone = rng.uniform(.85, 1.1, count)[np.floor(x*count).astype(int)]
        return tint(np.broadcast_to(rgb(colour), (1024, 1024, 3)), tone*(.86+.25*noise(rng, 1024, .8, 4, 300, 1, 12))*(1-.7*gap)), .5-.5*gap
    return make


def cells_tiles(seed, colour, count=10):
    """Square tiles with grey joints, a few of them cracked."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        i, j = np.floor(x*count).astype(int), np.floor(y*count).astype(int)
        edge = np.minimum(np.minimum(np.mod(x*count, 1), 1-np.mod(x*count, 1)), np.minimum(np.mod(y*count, 1), 1-np.mod(y*count, 1)))
        tone = rng.uniform(.93, 1.05, (count, count))[j, i]
        crack = (1-step(abs(noise(rng, 1024, 1.7, 2, 120)-.5), .001, .005))*(rng.random((count, count)) < .12)[j, i]
        tile = step(edge, .02, .05)
        colour_ = tint(np.broadcast_to(rgb(colour), (1024, 1024, 3)), tone*(.95+.08*noise(rng, 1024, 1.4, 1, 30)))
        return blend(blend(rgb('#7d766a')*np.ones_like(colour_), colour_, tile), rgb('#5a5148'), .6*crack), .5*tile
    return make


def window_on(b, x, y, z, w, h):
    """A plain window in a wall that looks to -y."""
    b.box((x-w/2, x+w/2), (y-.02, y+.04), (z, z+h), 'glass')
    for a in (x-w/2, x, x+w/2):
        b.box((a-.025, a+.025), (y-.04, y+.02), (z, z+h), 'clean')
    for c in (z, z+h):
        b.box((x-w/2, x+w/2), (y-.04, y+.02), (c-.025, c+.025), 'clean')


solid.MATERIALS.update(
    boards=(boards(100), 3, .93, 0), galv=(galvanised(101), 2, .5, .45), orange_sheet=(holes(102, '#d97a2e'), 1.5, .65, 0), orange_paint=(painted(103, '#cf742c', .94, .18), 3, .6, 0),
    brick_pave=(bricks(104, '#8a5647', '#b57863'), 1.6, .95, 0), track=(plain(105, '#5f6062', .16, .25), 3, .95, 0), track_blue=(plain(106, '#4f8fb8', .3, .2), 3, .9, 0),
    bus_red=(painted(107, '#a82f27', .975, .14), 4, .4, 0), cabin_yellow=(painted(108, '#d8b13c', .97, .14), 3, .4, 0), kiosk_yellow=(painted(109, '#c88f1c', .92, .2), 2.5, .65, 0),
    teal=(painted(110, '#2f8f88', .94, .18), 2.5, .6, 0), yellow_line=(painted(111, '#d0a22a', .84, .3, '#8a857b'), 2, .9, 0), white_line=(painted(112, '#d3d0c6', .84, .3, '#8a857b'), 2, .9, 0),
    timber=(slats(113, '#8a5f45', 10), 1.5, .85, 0), rubber=(plain(114, '#232324', .2, .1), 1, .9, 0), pad=(plain(115, '#9a4a3c', .25, .4), 1.5, .98, 0),
    cloth=(slats(116, '#8c2f45', 3), 3, .95, 0), seat=(holes(117, '#5f6669'), 1.2, .55, .3), ceiling=(plain(118, '#c9c6bd', .08), 3, .8, 0),
    plywood=(slats(124, '#b08d5f', 5), 2, .9, 0), pavers=(bricks(122, '#8f8a82', '#aaa59b'), 1.6, .95, 0), line_light=(plain(119, '#f4f1e6', 0), 1, .3, 0), screen=(plain(120, '#1d3436', .2), 1, .2, 0), clean=(painted(123, '#c8c5ba', .975, .2), 2.5, .6, 0), blue_sign=(painted(121, '#2b5f9a', .96, .12), 2, .6, 0))
solid.GLOW.update(line_light=(.9, .87, .78), screen=(.03, .1, .1))


def bench(b, x, y, z, long, kind='timber', turn=0.):
    b.at(x, y, z, turn=turn)
    for s in (-1, 1):
        b.box(sorted((s*(long/2-.35), s*(long/2-.2))), (-.2, .2), (0, .4), 'concrete')
    b.box((-long/2, long/2), (-.23, .23), (.4, .46), kind)
    b.at()
