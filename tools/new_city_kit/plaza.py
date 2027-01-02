"""The plaza of the lore: a floor that turns steps into light, trees that glow at night, poles that watch, and banners of light."""
from math import cos, pi, sin

import numpy as np
from PIL import Image

from base import COARSE, CURB, Build, wavy
import tower  # noqa: F401  for its materials
from tower import leaves
import grow


def kinetic():
    """A tile of 3 x 3 m of the kinetic floor: pale triangles that give way a little, with light in the gaps. It joins on all sides."""
    b = Build(301)
    b.box((-1.5, 1.5), (-1.5, 1.5), (CURB-.3, CURB-.03), 'floor_light')
    for i in range(3):
        for j in range(3):
            x, y = -1.5+i, -1.5+j
            g = .018
            a, c, d, e = np.array([x+g, y+g]), np.array([x+1-g, y+g]), np.array([x+1-g, y+1-g]), np.array([x+g, y+1-g])
            k = g*1.0
            tris = ((a, c-(k*1.4, 0), e-(0, k*1.4)), (d, e+(k*1.4, 0), c+(0, k*1.4))) if (i+j) % 2 == 0 else ((c, d-(0, k*1.4), a+(k*1.4, 0)), (e, a+(0, k*1.4), d-(k*1.4, 0)))
            for t in tris:
                b.extrude([tuple(p) for p in t], CURB-.03, CURB-b.rng.choice((0, 0, 0, .008)), 'pale_stone', axis='z', shade=b.rng.uniform(.9, 1.08))
    return b


def sidewalk():
    """A sidewalk of the centre, 3 x 3 m: pale stone, a planting strip on the street side, and a curb with a line of light. The street is at -y."""
    b = Build(302)
    b.box((-1.5, 1.5), (-1.36, -1.26), (CURB-.3, CURB+.1), 'shell')
    b.box((-1.5, 1.5), (-1.5, -1.36), (CURB-.3, CURB), 'pale_stone')
    b.box((-1.5, 1.5), (-1.503, -1.5), (.05, .09), 'cool')
    b.box((-1.5, 1.5), (-1.26, -.56), (CURB-.3, CURB+.03), 'soil')
    b.box((-1.5, 1.5), (-.56, -.46), (CURB-.3, CURB+.1), 'shell')
    for i in range(2):
        for j in range(2):
            b.box((-1.5+i*1.5+.006, i*1.5-.006), (-.46+j*.98+.006, -.46+(j+1)*.98-.006), (CURB-.3, CURB), 'pale_stone', shade=b.rng.uniform(.93, 1.05))
    leaves(b, [(x, y, CURB+.2) for x in np.linspace(-1.35, 1.35, 8) for y in (-1.05, -.77)], 300, .24, .13)
    return b


def channel():
    """3 m of a shallow stream in the plaza, 1.2 m wide, with stone edges and light under the water."""
    b = Build(303)
    for s in (-1, 1):
        b.box((-1.5, 1.5), sorted((s*.6, s*1.5)), (CURB-.3, CURB), 'pale_stone')
        b.box((-1.5, 1.5), sorted((s*.585, s*.6)), (CURB-.12, CURB-.085), 'cool')
    n = wavy(310)
    b.land(np.linspace(-1.5, 1.5, 13), np.linspace(-.6, .6, 7), lambda x, y: CURB-.05+.012*(n(x/3, y/3)-.5)*(abs(x) < 1.45), 'deep')
    b.box((-1.5, 1.5), (-.6, .6), (CURB-.3, CURB-.2), 'pale_stone')
    b.rocks([(-.7, .2, CURB-.16, .3), (.5, -.15, CURB-.16, .36), (.9, .3, CURB-.16, .2)], 'pale_stone')
    return b


def pole():
    """A light pole of 7.5 m, one white curve, with a ring of light, cameras, an air sensor and a small screen that asks nothing."""
    b = Build(304)
    b.at().lathe([(.34, 0), (.28, .08), (.13, .5)], 'shell', 20)
    path = [(0, 0, .45), (0, 0, 3), (0, -.05, 5.4), (0, -.35, 6.8), (0, -1.0, 7.45), (0, -1.8, 7.5)]
    b.pipe(path, [.12, .1, .085, .075, .07, .05], 'shell', 14)
    b.at(0, -1.75, 7.38).lathe([(.5, 0), (.62, 0), (.62, .09), (.5, .09), (.5, 0)], 'shell', 32)
    b.lathe([(.61, -.008), (.51, -.008)], 'cool', 32)
    b.at().beam((0, -1.1, 7.46), (0, -2.35, 7.44), .05, 'shell')
    for a in (.4, 2.5, 4.6):
        b.at(.16*cos(a), .16*sin(a)-.02, 4.6, turn=a).box((-.02, .16), (-.06, .06), (-.06, .06), 'shell')
        b.box((.16, .175), (-.04, .04), (-.04, .04), 'dark')
    b.at(0, -.02, 5.0).lathe([(.1, 0), (.17, .03), (.1, .06), (.17, .09), (.1, .12), (.17, .15), (.1, .18)], 'shell', 16)
    b.at()
    b.box((-.16, .16), (-.16, -.1), (1.3, 1.95), 'shell')
    b.box((-.13, .13), (-.165, -.16), (1.34, 1.91), 'screen')
    b.board('#16292b|#bfe9f2|BIENVENIDO|CIUDADANO', (-.12, -.168, 1.5), (.12, -.168, 1.5), (-.12, -.168, 1.72))
    b.lathe([(.128, .9), (.126, .94)], 'cool', 20)
    return b


def banner():
    """A banner of light cloth on a white mast, 9 m high, as they hang along the avenue. Its colours move from violet to cyan."""
    b = Build(305)
    b.at().lathe([(.3, 0), (.24, .08), (.1, .5)], 'shell', 18)
    b.pipe([(0, 0, .4), (0, 0, 9.0)], [.09, .05], 'shell', 12)
    for z in (8.7, 2.9):
        b.pipe([(0, 0, z), (1.75, 0, z)], [.04, .025], 'shell', 8)
    zs, xs = np.linspace(2.95, 8.65, 20), np.linspace(.1, 1.7, 9)
    grid = np.array([[(x, .16*sin(z*1.3+x*1.6)*min(1, (8.7-z)*.8, (z-2.9)*.8), z) for x in xs] for z in zs])
    uv = np.array([[(x/4, -z/4) for x in xs] for z in zs])
    b.sheet(grid, 'hologram', uv=uv)
    b.sheet(grid[:, ::-1]+(0, .012, 0), 'hologram', uv=uv[:, ::-1])
    return b


def glow_tree(out):
    """A street tree, 7 m high, whose leaves carry veins that shine blue green at night. Made with the tools of the plant kit."""
    out.mkdir(parents=True, exist_ok=True)
    sheet = grow.twig_sheet(320, ['#5d7f4a', '#6d9058', '#4f6f42', '#7fa070'], '#9cc2a4', '#8d8878', .075, .036, 7)
    a = np.array(sheet).astype(float)/255
    light = (a[..., :3].mean(-1)-.28).clip(0, 1)*(a[..., 3] > .4)
    rng = np.random.default_rng(321)
    size = a.shape[0]
    vein = (1-abs(grow.noise(rng, size, 1.2, 8, 400)-.5)/.1).clip(0, 1)**1.5
    shine = (light*(.35+1.5*vein))[..., None]*np.array([.25, .95, .85])
    glow = Image.fromarray(np.uint8((shine*255).clip(0, 255)))
    last = 1e9
    for level in range(3):
        p = grow.Plant(322, level)
        trunk = p.limb((0, 0, -.1), (.03, 0, 1), 2.7, .12, .2, 8)
        p.tube(trunk, np.linspace(.15, .11, len(trunk)), 16, 1, .8, lambda a, m: 1+.05*np.sin(3*a+m)+.5*np.exp(-m/.15), cap=True)
        ends = p.fork(trunk[-1]-grow.UP*.1, 5, (1.2, 2.6), (1.9, 2.8), (.085, .035), 1.2, 5, (.5, 1.8), (.8, 1.4), (.03, .009), .35, .3, 10)
        heart = np.array([*trunk[-1][:2], 4.9])
        p.tufts([e[-1] for e in ends], 1250, (.6, .6, .5), (.38, .58), heart, (2.4, 2.4, 2), .5, .45, .2)
        file = out/f"glow-tree{f'-lod{level}' if level else ''}.glb"
        count, _ = grow.save(file, 'glow-tree', p, grow.bark(323, '#a59f92', '#cfcabd', '#dedace', (3, 2), 512), sheet, (glow, 1.7))
        print(f'{file.name:28}{count:7} triangles  {file.stat().st_size/1e6:.1f} MB')


PIECES = {'kinetic-floor': kinetic, 'pale-sidewalk': sidewalk, 'water-channel': channel, 'sensor-pole': pole, 'light-banner': banner}
COARSE.update({'kinetic-floor': .1, 'sensor-pole': .6, 'light-banner': .5, 'water-channel': .2})
