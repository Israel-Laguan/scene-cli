"""Plants of the fields and the river bank. See plants.py."""
from math import cos, pi, sin

import numpy as np

from grow import UP, Leaves, bark, twig_sheet, unit


def oregano(p):
    """Three metres of an oregano row: low round bushes that touch. Put the rows 0.4 m apart, or 0.8 m with a furrow. 0.4 m high."""
    for i in range(8):
        x, r = -1.5+(i+.5)*.375+p.rng.normal(0, .02), p.rng.uniform(.17, .22)
        heart = np.array([x, p.rng.normal(0, .02), .02])
        lobes = [heart+unit((cos(a)*q, sin(a)*q, 1.1-q*.8))*(r*.62, r*.62, r*.75) for q, n in ((0, 1), (.7, 5), (1.3, 7)) for a in np.arange(n)*2*pi/n+q]
        p.tufts(lobes, 70, (.07, .07, .06), (.11, .16), heart, (r, r, r*1.4), .2, .3, .5, .02)
    return None, twig_sheet(61, ['#56682c', '#63773a', '#4a5a26', '#748548'], '#8b9a62', '#6a5a3c', .07, .042, 7, 1024)


def alfalfa(p):
    """A patch of 3 x 3 m of alfalfa in flower, to lay side by side. 0.6 m high."""
    rng = p.fine
    n, grow = p.few(900)
    for i in range(n):
        at = np.array([*rng.uniform(-1.5, 1.5, 2), -.03])
        a, k, size = rng.uniform(0, 2*pi), rng.integers(4), rng.uniform(.42, .62)*(1+(grow-1)*.25)
        cell = ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498)
        tone = np.array([.42, 1.1])*rng.uniform(.88, 1.1)
        p.card(at, unit((cos(a)*.35, sin(a)*.35, 1)), (-sin(a), cos(a), .1), size, size*.85*grow, cell, .25, unit((cos(a)*.35, sin(a)*.35, 1)),
               np.repeat(np.repeat(np.linspace(*tone, 2 if p.level else 3)[:, None, None], 2, 1), 3, 2), 2)
    return None, twig_sheet(62, ['#5c7d33', '#6d8f3e', '#4f6e2c', '#7b9a4c'], '#8fa868', '#6f8040', .055, .024, 8, 1024, (['#7c5a9c', '#8f6fb0', '#69488a'], .016, .8, (0, 3)), .35)


def vine_sheet():
    """Three pictures of shoots with lobed leaves, and one of grapes. The root is at the top."""
    s = Leaves(63)
    rng = s.rng
    tones = ['#6f8a3a', '#7d9646', '#5f7a30', '#8fa050', '#a59a4a']
    for k in range(3):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.005
        for branch in (-1, 0, 1):
            lean = branch*.3+rng.normal(0, .04)
            way = np.array([sin(lean), cos(lean)])
            s.line([(x0, y0), np.array([x0, y0])+way*.42], .0035, '#7a6238')
            for i, t in enumerate(np.linspace(.03, .37, 8)):
                at = np.array([x0, y0])+way*t
                s.lobed(np.clip(at, (x0-.15, y0), (x0+.15, 1)), lean+(1 if i % 2 else -1)*rng.uniform(.5, 1.2), rng.uniform(.085, .12), rng.choice(tones))
    x0, y0 = .75, .505
    s.line([(x0, y0), (x0, y0+.12)], .006, '#7a6238')
    for t in np.linspace(0, 1, 150):
        q = np.array([x0+rng.normal(0, 1)*.055*(1-t)**.6, y0+.06+.36*t])*s.big
        r = .0165*s.big
        tone = rng.choice(['#5a3450', '#6d4060', '#47283f', '#7d5a78'])
        s.draw.ellipse([*(q-r), *(q+r)], fill=s.tone(tone, .05))
        s.draw.ellipse([*(q-r*.55), *(q-r*.15)], fill=s.tone('#a58aa0', .03))
    return s.image()


def vine(p):
    """Three metres of a vine row on two wires, with two plants and one post. Put the rows 3 m apart. 1.9 m high."""
    rng = p.rng
    p.tube([(0, 0, -.2), (0, 0, 1.0), (.01, 0, 1.85)], .045, 7, 1, .8, shade=(.95, .9, .85), cap=True)
    if p.level < 2:
        for z in (.95, 1.5):
            p.tube([(-1.5, 0, z), (1.5, 0, z)], .003, 3, .2, .1, shade=.8)
    lobes, grapes = [], []
    for x in (-.75, .75):
        trunk = p.limb((x, rng.normal(0, .03), -.1), (rng.normal(0, .1), 0, 1), 1.05, .5, .3, 8)
        p.tube(trunk, np.linspace(.055, .035, len(trunk)), 10, 1, .8, lambda a, m: 1+.14*np.sin(3*a+m*7))
        for s in (-1, 1):
            arm = p.limb(trunk[-1], (s, 0, .08), .72, .12, -.1, 5)
            arm[:, 1] *= .5
            p.tube(arm, np.linspace(.028, .014, len(arm)), 7, 1, .8)
            lobes += [q+UP*h for q in arm for h in (.05, .3, .55, .72)]
            grapes += list(arm[1:])
    p.tufts(lobes, 240, (.16, .2, .16), (.34, .5), np.array([0, 0, 1.2]), (1.5, .42, .7), 1.2, .5, -.25)
    # No picture of grapes belongs among the shoots, so they come last and hang below.
    first = p.parts['leaf']
    for part in first:
        u, v = part[2][:, 0].min(), part[2][:, 1].min()
        if u > .49 and v > .49:
            part[2][:, 0] -= .5
    for i, at in enumerate(grapes[::1+p.level]):
        a = rng.uniform(0, 2*pi)
        for q in range(2 if p.level < 2 else 1):
            b = a+q*pi/2
            p.card(at-UP*.02+(0, rng.normal(0, .07), 0), (0, 0, -1), (cos(b), sin(b), 0), .27, .2, (.6, .9, .505, .99), 0, (cos(a), sin(a), .3), .9, 1)
    return bark(64, '#33281f', '#85745f', '#9a8a74', (5, 2), 512), vine_sheet()


def bobo(p):
    """Pajaro bobo, Tessaria integrifolia: a thicket of thin grey poles with leaves near the top, on damp gravel. 4 m."""
    rng = p.rng
    lobes = []
    for i in range(16):
        r, a = 1.0*((i+.5)/16)**.5, i*2.39996
        high = rng.uniform(2.6, 4.0)
        pole = p.limb((r*cos(a), r*sin(a), -.1), (cos(a)*r*.12, sin(a)*r*.12, 1), high, .1, .1, 8)
        p.tube(pole, np.linspace(.026, .008, len(pole)), 6, 1, .8)
        for j in range(6):
            at = pole[max(1, len(pole)-1-(j >> p.level))]
            b = rng.uniform(0, 2*pi)
            twig = p.limb(at, (cos(b), sin(b), 1.6), rng.uniform(.25, .5), .2, .2, 2)
            lobes += [at, twig[-1]]
    p.tufts(lobes, 900, (.2, .2, .3), (.24, .38), np.array([0, 0, 2.3]), (1.35, 1.35, 1.8), .2, .55, .9)
    return bark(65, '#5f574a', '#a39a86', '#b3aa96', (3, 2), 512), twig_sheet(65, ['#6f8055', '#63744a', '#7d8d64', '#586841'], '#8b9a74', '#8a7f62', .1, .017, 9, 2048, (['#9a6a94', '#b084aa', '#86577f'], .014, .7, (1,)), .3)


def totora_sheet():
    """Four pictures of upright blades. The root is at the top, and the blades narrow to points."""
    s = Leaves(66, 1024)
    rng = s.rng
    for k in range(4):
        for _ in range(9):
            tone = rng.choice(['#7f9448', '#6f8440', '#8fa055', '#b09a5c', '#9a8a50'])
            s.blade(((k+.5)/4+rng.uniform(-.05, .05), .0), rng.normal(0, .05), rng.uniform(.7, .97), .016, tone, rng.normal(0, .07), .35, '#a5ad70')
    return s.image()


def totora(p):
    """Totora, Typha domingensis: upright blades and brown heads in shallow water. A clump 1.3 m wide and 2.4 m high."""
    rng = p.fine
    n, grow = p.few(85)
    for i in range(n):
        r, a = .6*((i+.5)/n)**.5, i*2.39996
        b, k, high = rng.uniform(0, 2*pi), rng.integers(4), rng.uniform(1.6, 2.4)
        tone = np.linspace(.5, 1.1, max(1, 4 >> p.level)+1)[:, None, None]*np.ones((1, 2, 3))*rng.uniform(.9, 1.1)
        p.card((r*cos(a), r*sin(a), -.1), (cos(a)*r*.25, sin(a)*r*.25, 1), (cos(b), sin(b), 0), high, .36*grow, (k/4+.01, k/4+.24, 0, .99), .12, unit((cos(a)*r, sin(a)*r, .6)), tone, 4)
    for i in range((16, 9, 5)[p.level]):
        r, a = .55*((i+.5)/(16, 9, 5)[p.level])**.5, i*2.39996+1
        high = p.rng.uniform(1.8, 2.3)
        foot, top = np.array([r*cos(a), r*sin(a), -.05]), np.array([r*cos(a)*1.3, r*sin(a)*1.3, high])
        way = unit(top-foot)
        p.tube([foot, top], .006, 4, .3, .2, shade=(1, 1.15, .6))
        p.tube([top-way*.02, top, top+way*.2, top+way*.22], (.004, .016, .016, .004), 8, 1, 2, shade=(.44, .28, .19))
        p.tube([top+way*.22, top+way*.36], (.005, .002), 3, .2, 1, shade=(1, .85, .5))
    return bark(67, '#a09a72', '#b9b28a', '#b0a880', (1, 1), 512), totora_sheet()


PLANTS = {'oregano-row': (oregano, 1), 'alfalfa-patch': (alfalfa, 2), 'vine-row': (vine, 3), 'pajaro-bobo': (bobo, 4), 'totora-reed': (totora, 5)}
