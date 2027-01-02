"""Public buildings: a black library, a museum on pillars, a white landmark, a covered court, a school and a hospital. Ideas and proportions come from many buildings, and none is a copy."""
from math import cos, pi, sin

import numpy as np

from base import COARSE, CURB, DUST, Build, blend, noise, painted, plain, rail, rgb, solid, step, tint, wavy
import market  # noqa: F401  for its materials
from solid import unit


def slate(seed):
    """Small dark tiles in rows. Some were changed and are lighter, and rain has left long grey marks."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        row = np.floor(y*16).astype(int)
        u = np.mod(x*6+rng.uniform(0, 1, 16)[row], 6)
        col = np.floor(u).astype(int)
        edge = np.minimum(np.minimum(np.mod(u, 1), 1-np.mod(u, 1))/6, np.minimum(np.mod(y*16, 1), 1-np.mod(y*16, 1))/16)
        tone = rng.uniform(.75, 1.15, (16, 6))+(rng.random((16, 6)) < .06)*.7
        colour = tint(np.broadcast_to(rgb('#33302d'), (1024, 1024, 3)), tone[row, col])
        colour = blend(colour, rgb('#8b8780'), .4*step(noise(rng, 1024, 1., 3, 150, 1, 14), .72, 1))
        tile = step(edge, .0006, .003)
        return tint(colour, .5+.5*tile), .4*tile+.3*np.mod(y*16, 1)
    return make


def copper(seed):
    """Green copper plates that age at different speeds, with small holes, and some new ones."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        i, j = np.floor(x*6).astype(int), np.floor(y*4).astype(int)
        age = rng.uniform(0, 1, (4, 6))[j, i]
        edge = np.minimum(np.minimum(np.mod(x*6, 1), 1-np.mod(x*6, 1))/6, np.minimum(np.mod(y*4, 1), 1-np.mod(y*4, 1))/4)
        colour = blend(np.broadcast_to(rgb('#47685c'), (1024, 1024, 3)), rgb('#6f9a86'), .6*age+.4*noise(rng, 1024, 1.3, 1, 60))
        colour = blend(colour, rgb('#9c6a4a'), (age > .95)*.35)
        hole = 1-step(np.hypot(np.mod(x*72, 1)-.5, np.mod(y*72, 1)-.5), .2, .3)
        streak = step(noise(rng, 1024, 1., 4, 200, 1, 14), .75, 1)
        return tint(colour, (1-.3*hole)*(1-.3*streak)*(.6+.4*step(edge, .0008, .003))), .5-.3*hole
    return make


solid.MATERIALS.update(
    slate=(slate(500), 3, .6, 0), copper=(copper(501), 6, .7, .1), court_blue=(plain(502, '#4f7fa6', .18, .1), 5, .6, 0), court_green=(plain(503, '#5f8a73', .18, .1), 5, .6, 0),
    render_white=(painted(504, '#cfcabd', .95, .2, '#a39a88'), 4, .92, 0), louvre_red=(painted(505, '#8c2f2c', .94, .18), 2.5, .65, 0), tower_yellow=(painted(506, '#cfa63a', .94, .16), 4, .7, 0),
    old_white=(painted(507, '#d8d4c9', .96, .3, '#a79f90'), 6, .8, 0), step_paint=(painted(508, '#3f8a80', .78, .2, '#a29a8c'), 2, .9, 0), fascia_red=(painted(509, '#b02d40', .97, .14), 4, .6, 0), vinyl=(plain(510, '#a9b4bd', .08), 3, .5, 0))


def on_face(b, q, u, v, w, h, kind, out=.03, frame=None):
    """A small window on a slanted wall. q are its corners: low left, low right, top right, top left. u and v go from 0 to 1, w and h are metres."""
    q = np.asarray(q, float)
    # A slanted wall is two flat triangles, and the window lies on one of them.
    if u > v:
        p, n = q[0]*(1-u)+q[1]*(u-v)+q[2]*v, unit(np.cross(q[1]-q[0], q[2]-q[0]))
    else:
        p, n = q[0]*(1-v)+q[2]*u+q[3]*(v-u), unit(np.cross(q[2]-q[0], q[3]-q[0]))
    right = unit(np.cross((0, 0, 1), n))
    up = np.cross(n, right)
    for grow, d, k in (((.07, out*.6, frame), (0, out, kind)) if frame else ((0, out, kind),)):
        a, c = right*(w/2+grow), up*(h/2+grow)
        b.quads([p-a-c+n*d, p+a-c+n*d, p+a+c+n*d, p-a+c+n*d], k)


def library():
    """A library like a black rock, 20 x 16 m and 17 m high, with small windows strewn over it, on a plinth of raw concrete. The door is a cut at the foot."""
    b = Build(501)
    low = np.array([(-8.5, -6.5), (7.0, -7.2), (9.6, 2.5), (5.5, 7.4), (-7.0, 6.8), (-9.8, .8)])
    top = np.array([(-6.6, -5.0), (5.2, -7.6), (8.8, .8), (6.4, 5.4), (-4.6, 7.2), (-8.6, 2.2)])
    hs = np.array([13.6, 16.4, 17.2, 14.8, 12.8, 12.6])
    b.extrude([tuple(p*1.13) for p in low], -.6, .9, 'boards', axis='z')
    walls = []
    for i in range(6):
        j = (i+1) % 6
        q = [(*low[i], .9), (*low[j], .9), (*top[j], hs[j]), (*top[i], hs[i])]
        b.add([(q[0], q[1], q[2]), (q[0], q[2], q[3])], 'slate')
        walls.append(q)
    c = (*top.mean(0), hs.mean()+.3)
    b.add([((*top[i], hs[i]), (*top[(i+1) % 6], hs[(i+1) % 6]), c) for i in range(6)], 'slate', shade=.9)
    rng = b.rng
    for q in walls:
        wide = np.linalg.norm(np.array(q[1])-q[0])
        taken = []
        for _ in range(int(wide*4)):
            u, v = rng.uniform(.08, .92), rng.uniform(.2, .92)
            if any(abs(u-a)*wide < .95 and abs(v-c)*14 < .95 for a, c in taken):
                continue
            taken.append((u, v))
            on_face(b, q, u, v, .65, .65, 'office' if rng.random() < .35 else 'pane', .07, 'clean')
    b.extrude([(-3.4, .9), (2.6, .9), (1.8, 4.6), (-2.9, 4.1)], -7.35, -5.0, 'boards', axis='y')
    b.extrude([(-2.9, .9), (2.1, .9), (1.45, 4.2), (-2.5, 3.8)], -7.4, -7.34, 'glass', axis='y')
    for x in (-1.6, -.4, .8):
        b.beam((x, -7.44, .9), (x*.92, -7.44, 4.0), .07, 'rubber')
    for i in range(6):
        b.box((-5-i*.3, 4+i*.3), (-9.9+i*.0-(5-i)*.35, -7.2), (-.6, .9-i*.15-.0), 'boards') if i == 0 else b.box((-5-i*.3, 4+i*.3), (-9.9-i*.35, -9.9-(i-1)*.35), (-.6, .9-i*.15), 'boards')
    b.board('#948f85|#26231f|BIBLIOTECA|DEL CERRO', (4.4, -8.16, -.0), (7.6, -8.3, -.0), (4.4, -8.16, .85))
    for x in np.linspace(-9, 9, 30):  # a skirt of white rods where the rock meets the plinth
        b.beam((x, 7.9-.02*x*x*.3, .9), (x+.1, 7.3-.02*x*x*.3, 2.6), .035, 'galv')
    return b


def museum():
    """A museum of memory: one long box of green copper, 36 x 11 m, that lies on four pillars over a pool and a sunken plaza."""
    b = Build(502)
    x0, x1, y0, y1, z0, z1 = -18, 18, -5.5, 5.5, 6.0, 14.5
    b.box((x0, x1), (y0, y1), (z0, z0+.5), 'boards')
    b.box((x0, x1), (y0, y1), (z1-.4, z1), 'boards')
    for s in (-1, 1):
        for k, (a, c) in enumerate(zip(np.arange(x0, x1, 6), np.arange(x0+6, x1+1, 6))):
            b.quads([(a, s*(y1-.05), z0+.5), (c, s*(y1-.05), z0+.5), (c, s*(y1-.05), z1-.4), (a, s*(y1-.05), z1-.4)][::1 if s < 0 else -1], 'copper')
            p, q = ((a, s*(y1+.02), z0+.5), (c, s*(y1+.02), z1-.4)) if k % 2 else ((a, s*(y1+.02), z1-.4), (c, s*(y1+.02), z0+.5))
            b.beam(p, q, .14, 'iron')
        for x in np.arange(x0, x1+1, 6):
            b.beam((x, s*(y1+.02), z0+.3), (x, s*(y1+.02), z1-.2), .1, 'iron')
        b.quads([(s*(x1-.05), -s*y1, z0+.5), (s*(x1-.05), s*y1, z0+.5), (s*(x1-.05), s*y1, z1-.4), (s*(x1-.05), -s*y1, z1-.4)], 'clear')
        for y in (-3.6, -1.8, 0, 1.8, 3.6):
            b.beam((s*(x1-.02), y, z0+.5), (s*(x1-.02), y, z1-.4), .1, 'iron')
    for x in (-12.5, 12.5):
        b.box((x-3.2, x+3.2), (-4.4, 4.4), (-1.2, 2.2), 'boards')
        for y in (-3.3, 3.3):
            b.extrude([(x-.9, 2.2), (x+.9, 2.2), (x+.55, 6.0), (x-.55, 6.0)], y-.6, y+.6, 'boards', axis='y')
        b.box((x-2.6, x+2.6), (-3.9, 3.9), (2.2, 2.6), 'lit_pane')
    b.box((-9.3, 9.3), (-4.4, 4.4), (-1.3, -1.0), 'pale_stone')
    b.box((-22, -9.3), (-9.5, 9.5), (-1.3, -.18), 'boards')
    b.quads([(-21.5, -9, -.14), (-9.6, -9, -.14), (-9.6, 9, -.14), (-21.5, 9, -.14)], 'murky')
    for i in range(7):  # the steps where everyone sits
        b.box((-8, 8), (-4.4-(i+1)*.42, -4.4-i*.42), (-1.3, -1.0+(i+1)*.145), 'boards')
    b.extrude([(9.5, -.2), (22, -.2), (9.5, 2.2)], -6.6, -4.5, 'boards', axis='y')
    rail(b, [(22, -6.5, 0), (9.5, -6.5, 2.2)], 'galv', 1.0, 2)
    b.board('#948f85|#26231f|MUSEO DEL RÍO', (-15.6, -4.42, .5), (-9.4, -4.42, .5), (-15.6, -4.42, 1.5))
    for i, x in enumerate(np.linspace(-7.5, 7.5, 12)):  # a wall of names along the sunken plaza
        b.box((x-.55, x+.55), (4.0, 4.15), (-1.0, .9), 'clear')
    return b


def landmark():
    """A white hall by the port, 54 m long and 17 m high, whose roof reaches 14 m over the square. Its wings once followed the sun. Some are stuck now, and the white is grey where nobody can reach."""
    b = Build(503)
    xs = np.linspace(-27, 27, 28)
    spine = lambda x: 13.5+3.2*np.sin((x+27)/54*pi*.9+.25)
    half = lambda x: 9.5*np.clip(np.sin(np.clip((x+31)/58, 0, 1)*pi), .1, 1)**.55
    a = np.linspace(-1, 1, 15)
    grid = [[(x, v*half(x), spine(x)-.9*abs(v)**2.3*(3.2+.03*x)) for v in a] for x in xs]
    g = np.array(grid)
    b.sheet(np.transpose(g, (1, 0, 2)), 'old_white')
    b.sheet(np.transpose(g, (1, 0, 2))[:, ::-1]-(0, 0, .55), 'old_white', shade=.9)
    for k in (0, -1):  # the thickness of the roof at its two tips
        tip = np.array([g[k]-(0, 0, .55), g[k]])
        b.sheet(tip, 'old_white')
        b.sheet(tip[:, ::-1]+(.02*(1 if k else -1), 0, 0), 'old_white')
    for s in (0, -1):
        edge = g[:, s]
        b.pipe(edge-(0, 0, .28), .32, 'old_white', 10)
    rng = b.rng
    for i, x in enumerate(np.arange(-20, 24, 1.6)):  # wings with solar cells
        for s in (-1, 1):
            stuck = rng.random() < .16
            lift = .25+.35*sin(i*.35) if not stuck else rng.uniform(-.1, 1.0)
            w = half(x)
            root = np.array([x, s*w*.35, spine(x)+.25])
            tip = np.array([x+.5, s*(w+3.4), spine(x)-.4+2.6*lift])
            b.quads([root-(.62, 0, 0), root+(.62, 0, 0), tip+(.4, 0, 0), tip-(.4, 0, 0)][::s], 'solar')
            b.quads([root-(.62, 0, .07), root+(.62, 0, -.07), tip+(.4, 0, -.07), tip-(.4, 0, .07)][::-s], 'old_white')
            b.beam(root, tip, .16, 'old_white', .2)
    # The body below: glass between white ribs, on a dark base.
    for s in (-1, 1):
        for x0, x1 in zip(np.arange(-19, 12, 2.), np.arange(-17, 14, 2.)):
            f = lambda x, z: (x, s*(half(x)*.74-(8-z)*.16), z)
            zt = [spine(x)-4.0 for x in (x0, x1)]
            b.quads([f(x0, .9), f(x1, .9), f(x1, zt[1]), f(x0, zt[0])][::1 if s < 0 else -1], 'clear')
            b.beam(f(x0, .5), f(x0, zt[0]+.6), .24, 'old_white', .5)
    b.extrude([(-21, -6.2), (12.5, -6.2), (14, 0), (12.5, 6.2), (-21, 6.2), (-23, 0)], -.4, .9, 'boards', axis='z')
    b.quads([(12.6, -6.0, .9), (12.6, 6.0, .9), (12.6, 6.4, spine(12.6)-4), (12.6, -6.4, spine(12.6)-4)], 'clear')
    for y in (-4, -2, 0, 2, 4):
        b.beam((12.7, y, .9), (12.7, y*1.05, spine(12.6)-3.6), .16, 'old_white')
    b.box((12.7, 13.6), (-2, 2), (.9, 3.6), 'fascia_red')
    b.box((13.55, 13.64), (-1.6, 1.6), (.9, 3.3), 'glass')
    for i in range(6):
        b.box((13.6+i*.35, 13.95+i*.35), (-3, 3), (-.4, .9-i*.15), 'boards')
    b.board('#948f85|#26231f|CASA DEL MAÑANA', (14.02, -5.7, .1), (14.2, -3.2, .1), (14.02, -5.7, .7))
    for k in range(5):  # a part that is closed for repair
        b.beam((-19+k*1.4, -8.6, 0), (-19+k*1.4, -8.6, 2), .06, 'galv')
    b.box((-19.1, -13.3), (-8.63, -8.58), (.15, 1.95), 'stall_green')
    b.board('#6c8479|#efe6c8|EN REPARACIÓN DESDE 2066', (-18.8, -8.64, .9), (-13.6, -8.64, .9), (-18.8, -8.64, 1.5))
    return b


def sports():
    """A covered court that is the real square of its district, 33 x 26 m: blue floor with the lines of three games, concrete stands, an arched roof, and lights that stay on."""
    b = Build(504)
    b.box((-16.5, 16.5), (-13, 13), (-.3, .0), 'concrete')
    b.box((-15, 15), (-8.5, 8.5), (0, .015), 'court_green')
    b.box((-14, 14), (-7.5, 7.5), (.015, .025), 'court_blue')
    line = lambda x, y, kind='clean': b.box(x, y, (.025, .031), kind)
    for y in (-7.5, 7.42):
        line((-14, 14), (y, y+.08))
    for x in (-14, -.04, 13.92):
        line((x, x+.08), (-7.5, 7.5))
    for x0, x1 in ((-9, 9),):
        for y in (-4.5, 4.45):
            line((x0, x1), (y, y+.05), 'yellow_line')
        for x in (-9, -3, 2.95, 8.95):
            line((x, x+.05), (-4.5, 4.5), 'yellow_line')
    for s in (-1, 1):
        t = np.linspace(-pi/2, pi/2, 15)
        for a, c in zip(t, t[1:]):
            p, q = (np.array([s*(14-6*cos(v)*(1)), 6*sin(v), .029]) for v in (a, c))
            b.beam(p, q, .08, 'clean', .006)
        # Goal and hoop in one frame.
        x = s*14.3
        for y in (-1.5, 1.5):
            b.beam((x, y, 0), (x, y, 2.05), .08, 'louvre_red')
            b.beam((x+s*.9, y, 0), (x, y, 2.05), .05, 'louvre_red')
        b.beam((x, -1.5, 2.05), (x, 1.5, 2.05), .08, 'louvre_red')
        b.beam((x+s*.8, 0, 0), (x+s*.2, 0, 3.4), .14, 'louvre_red')
        b.box(sorted((x-s*.35, x-s*.4)), (-.9, .9), (2.9, 3.95), 'clean')
        b.beam((x+s*.2, 0, 3.4), (x-s*.35, 0, 3.4), .09, 'louvre_red')
        b.pipe([(x-s*.63+.23*cos(a), .23*sin(a), 3.05) for a in np.linspace(0, 2*pi, 13)], .012, 'orange_paint', 5)
    for i in range(5):  # stands on +y
        b.box((-14, 14), (9.3+i*.7, 10+i*.7), (0, .42*(i+1)), 'boards')
        for x in np.arange(-13.5, 14, 4.5):
            b.box((x, x+3.9), (9.33+i*.7, 9.72+i*.7), (.42*(i+1), .42*(i+1)+.05), ('court_blue', 'tower_yellow', 'louvre_red')[i % 3])
    span = 12.6
    top = lambda y: 7.6+3.9*(1-(y/span)**2)
    for x in np.linspace(-15, 15, 7):
        for s in (-1, 1):
            b.box((x-.25, x+.25), sorted((s*12.3, s*12.8)), (0, 7.4), 'boards')
            b.box((x-.28, x+.28), sorted((s*12.27, s*12.83)), (0, 1.6), 'floor_tile')
        ys = np.linspace(-span, span, 15)
        up, low = [np.array([x, y, top(y)]) for y in ys], [np.array([x, y, top(y)-.9+.5*(y/span)**4]) for y in ys]
        b.pipe(up, .07, 'clean', 8)
        b.pipe(low, .06, 'clean', 8)
        for i in range(14):
            b.beam(low[i], up[i+1] if i % 2 else up[i], .05, 'clean')
            b.beam(low[i+1] if i % 2 == 0 else low[i], up[i] if i % 2 == 0 else up[i+1], .05, 'clean')
    ys = np.linspace(-span-.8, span+.8, 17)
    for i in range(16):
        kind = 'clear' if i in (5, 10) else 'zinc'
        q = [(-16, ys[i], top(ys[i])+.12), (16, ys[i], top(ys[i])+.12), (16, ys[i+1], top(ys[i+1])+.12), (-16, ys[i+1], top(ys[i+1])+.12)]
        b.quads(q, kind)
        b.quads([tuple(np.array(p)-(0, 0, .05)) for p in q[::-1]], kind, shade=.75)
    for x in (-12.5, -4.2, 4.2, 12.5):
        for y in (-5, 5):
            b.box((x-.3, x+.3), (y-.18, y+.18), (top(y)-1.15, top(y)-1.0), 'clean')
            b.box((x-.26, x+.26), (y-.15, y+.15), (top(y)-1.17, top(y)-1.15), 'cool')
    for k, y in enumerate((-9.5, 8.8)):  # bunting
        pts = [(x, y, 6.6+.5*((x-c)/5)**2) for c in (-10, 0, 10) for x in np.linspace(c-5, c+5, 9)]
        b.pipe(pts, .01, 'rubber', 4)
        for i, p in enumerate(pts[::1]):
            t = [(p[0]-.14, y, p[2]), (p[0]+.14, y, p[2]), (p[0], y, p[2]-.34)]
            kind = ('louvre_red', 'tower_yellow', 'teal', 'clean')[i % 4]
            b.add([t, t[::-1]], kind)
    b.box((-8, 8), (-12.95, -12.85), (5.6, 6.9), 'tower_yellow')
    b.board('#cfa63a|#26231f|POLIDEPORTIVO SAN ISIDRO', (-7.8, -12.96, 5.75), (7.8, -12.96, 5.75), (-7.8, -12.96, 6.75))
    return b


def school():
    """A bay of a public school, 6 m long, 10 m deep and two floors high: open corridors in front, classrooms behind red louvres, bare concrete. Put several in a row."""
    b = Build(505)
    for k in range(2):
        z = k*3.5
        b.box((-3, 3), (-5, 5), (z-.25, z), 'boards')
        for x in (-3,):
            for y in (-4.7, -2.1, 4.6):
                b.box((x, x+.4), (y, y+.4), (z, z+3.25), 'boards')
        b.box((-3, 3), (-5, -4.85), (z if k else -.1, z+1.1 if k else .0), 'boards')
        if k:
            b.beam((-3, -4.92, z+1.16), (3, -4.92, z+1.16), .05, 'step_paint')
        b.box((-3, 3), (-2.0, -1.9), (z, z+1.0), 'stall_sand')
        for x0 in (-2.6, .5):
            for i in range(9):
                b.at(0, -1.95, z+1.1+i*.2, tip=.6).box((x0, x0+2.2), (-.09, .09), (-.012, .012), 'louvre_red')
            b.at()
            for x in (x0-.03, x0+1.1, x0+2.2):
                b.beam((x, -1.95, z+1.0), (x, -1.95, z+2.9), .06, 'louvre_red')
        b.box((-.35, .45), (-2.02, -1.88), (z, z+2.2), 'step_paint')
        b.box((-3, 3), (-2.0, -1.9), (z+2.9, z+3.25), 'render_white')
        b.box((-3, 3), (4.85, 5), (z, z+1.0), 'stall_sand')
        b.box((-3, 3), (4.9, 4.95), (z+1.0, z+2.7), 'glass')
        for x in np.linspace(-3, 3, 7):
            b.beam((x, 5.0, z+1.0), (x, 5.0, z+2.7), .04, 'louvre_red')
        b.box((-3, 3), (4.85, 5), (z+2.7, z+3.25), 'render_white')
        b.box((-2.2, .2), (-1.0, -.8), (z+2.95, z+3.0), 'line_light')
    b.box((-3, 3), (-5.8, 5.4), (6.75, 7.0), 'boards')
    b.box((-3, 3), (-5.8, -5.65), (7.0, 7.25), 'boards')
    b.board('#b09a78|#5c2a24|3° B', (-.3, -2.03, 2.3), (.4, -2.03, 2.3), (-.3, -2.03, 2.6))
    return b


def school_gate():
    """The wall of the school on the street, 9 m long: a red gate, a mural, and the steps where mothers wait at noon."""
    b = Build(506)
    b.box((-4.5, -1.6), (-.1, .1), (-.2, 2.9), 'render_white')
    b.box((1.6, 4.5), (-.1, .1), (-.2, 2.9), 'render_white')
    for x in (-1.75, 1.55):
        b.box((x, x+.3), (-.2, .2), (-.2, 3.4), 'boards')
    b.box((-2.2, 2.2), (-.25, .25), (3.3, 3.55), 'boards')
    b.at(-1.45, 0, 0, turn=.5).box((0, 1.45), (-.03, .03), (.08, 2.7), 'louvre_red')
    b.at().box((0, 1.5), (-.03, .03), (.08, 2.7), 'louvre_red')
    b.box((.5, 1.1), (-.04, .04), (.3, 2.1), 'glass')
    colours = ('court_blue', 'tower_yellow', 'louvre_red', 'step_paint', 'orange_paint')
    rng = b.rng
    for i in range(16):  # a mural of hills, a river and flowers
        x = -4.3+.17*i
        h = .9+.55*sin(i*.55)+.1*rng.random()
        b.box((x, x+.175), (-.106, -.1), (.35, .35+h), 'step_paint')
        b.box((x, x+.175), (-.107, -.1), (.3, .55+.12*sin(i*.9)), 'court_blue')
    for x, z, k in ((-3.9, 2.1, 1), (-3.1, 2.3, 2), (-2.3, 2.0, 4)):
        for a in np.linspace(0, 2*pi, 7)[:-1]:
            b.at(x+.16*cos(a), -.11, z+.16*sin(a), tip=pi/2).lathe([(.01, 0), (.1, 0)][::-1], colours[k], 10)
        b.at(x, -.115, z, tip=pi/2).lathe([(.01, 0), (.09, 0)][::-1], 'clean', 10)
    b.at()
    b.board('#cfcabd|#8c2f2c|COLEGIO|RÍO DE LAS FLORES', (1.95, -.11, 1.5), (4.3, -.11, 1.5), (1.95, -.11, 2.5))
    for i, x in enumerate(np.arange(-4.4, 4.5, .14)):
        if abs(x) > 1.8:
            b.beam((x, 0, 2.9), (x, 0, 3.15), .012, 'iron')
    for i in range(2):
        b.box((-1.9-i*.3, 1.9+i*.3), (-.6-i*.35, -.2), (-.2, .07-i*.0-.07*i+.07), 'step_paint')
    return b


def water_tower():
    """The round water tower of a school or a barrio, 15 m high, in one strong yellow, with a ladder and a number."""
    b = Build(507)
    b.lathe([(1.5, -.3), (1.35, 0), (1.1, 1), (1.0, 9.5), (1.3, 10.3), (2.3, 11.6), (2.45, 12), (2.45, 14.2), (2.3, 14.5), (.5, 14.9), (.01, 14.9)], 'tower_yellow', 36)
    b.lathe([(2.47, 12.3), (2.47, 12.8)], 'clean', 36)
    for y in (-.22, .22):
        b.beam((1.45, y, .8), (1.25, y, 10.4), .05, 'galv')
        b.beam((1.25, y, 10.4), (2.65, y, 11.9), .05, 'galv')
        b.beam((2.65, y, 11.9), (2.65, y, 15.0), .05, 'galv')
    for z in np.arange(1, 10.4, .33):
        x = 1.45-.2*(z-.8)/9.6
        b.beam((x, -.22, z), (x, .22, z), .028, 'galv')
    for z in np.arange(12, 15, .33):
        b.beam((2.65, -.22, z), (2.65, .22, z), .028, 'galv')
    b.pipe([(-1.15, 0, 0), (-1.1, 0, 9.5), (-1.5, 0, 10.6)], .09, 'galv', 10)
    b.board('#cfa63a|#26231f|AGUA', (-.75, -2.47, 13.0), (.75, -2.47, 13.0), (-.75, -2.47, 13.9))
    return b


def hospital():
    """The emergency entrance of a hospital, 24 m wide: three white floors with strip windows, a red roof over the ambulances, and a kerb where families wait all night."""
    b = Build(508)
    for k in range(3):
        z = 4.2+(k-1)*3.6 if k else 0
        h = 4.2 if not k else 3.6
        b.box((-12, 12), (0, 10), (z if k else -.3, z+(1.0 if k else h)), 'render_white') if k else b.box((-12, 12), (.6, 10), (-.3, 4.2), 'render_white')
        if k:
            b.box((-12, 12), (.25, 9.9), (z+1.0, z+2.7), 'glass')
            b.box((-12, 12), (0, 10), (z+2.7, z+3.6), 'render_white')
            for x in np.arange(-12, 12.1, 1.5):
                b.box((x-.05, x+.05), (.12, .3), (z+1.0, z+2.7), 'galv')
            b.box((-12, 12), (-.25, 0), (z+2.66, z+2.76), 'render_white')
            for x in (-9.5, -4, 1.5, 7):
                b.box((x, x+.9), (-.35, .0), (z+.35, z+.95), 'galv')
    top = 4.2+2*3.6
    b.box((-12, 12), (.02, 9.98), (top, top+.03), 'concrete')
    b.box((-12, 12), (-.03, .25), (top, top+.5), 'render_white')
    for x0, x1 in ((-12, -6.5), (6.5, 12)):
        b.box((x0+.4, x1-.4), (.55, .6), (1.2, 2.8), 'glass')
    b.box((-3, 3), (.5, .6), (0, 3.0), 'lit_pane')
    for x in (-3, -1.5, 0, 1.5, 3):
        b.beam((x, .47, 0), (x, .47, 3.0), .08, 'galv')
    # The deep roof.
    b.box((-9, 9), (-9, .6), (3.9, 4.15), 'render_white')
    b.box((-9.1, 9.1), (-9.15, -9), (3.5, 4.6), 'fascia_red')
    for s in (-1, 1):
        b.box(sorted((s*9, s*9.15)), (-9.15, .6), (3.5, 4.6), 'fascia_red')
    b.box((-8.9, 8.9), (-8.95, .5), (3.86, 3.9), 'ceiling')
    for x in (-6, -2, 2, 6):
        for y in (-7, -3):
            b.box((x-.9, x+.9), (y-.08, y+.08), (3.83, 3.86), 'cool')
    for x in (-8.2, 8.2):
        for y in (-8.2, -2):
            b.at().pipe([(x, y, -.1), (x, y, 3.9)], .2, 'render_white', 18)
            b.at(x, y, 0).lathe([(.215, .1), (.215, 1.0)], 'yellow_line', 18)
        b.at()
    b.board('#b02d40|#f3efe4|EMERGENCIA', (-4.5, -9.16, 3.62), (4.5, -9.16, 3.62), (-4.5, -9.16, 4.48))
    b.board('#cfcabd|#3a5a86|HOSPITAL DEL SUR', (-7, -.045, 7.0), (7, -.045, 7.0), (-7, -.045, 7.68))
    b.extrude([(-9, -.02), (-5, -.02), (-5, .15), (-7, .15)], -.9, .5, 'concrete', axis='y')
    b.box((-5, 5), (-1.2, .6), (-.3, .15), 'concrete')
    for x0 in (-11.6, 9.4):
        b.box((x0, x0+2.2), (-3.5, -3.1), (-.1, .45), 'yellow_line')
    b.box((10.2, 10.85), (-9.6, -9.35), (0, 3.5), 'fascia_red')
    b.board('#b02d40|#f3efe4|H|24 H', (10.22, -9.61, 1.6), (10.83, -9.61, 1.6), (10.22, -9.61, 3.3))
    for i in range(5):
        b.box((-7.6+i*.55, -7.15+i*.55), (-.1, .35), (.42, .47), 'court_blue')
        b.box((-7.6+i*.55, -7.15+i*.55), (.33, .38), (.47, .9), 'court_blue')
        b.beam((-7.37+i*.55, .1, 0), (-7.37+i*.55, .1, .42), .05, 'galv')
    return b


def ambulance():
    """An electric ambulance, 5.8 m long, white with a red band. Its front looks to -y."""
    b = Build(509)
    from mine_pit import small_wheel
    for s in (-1, 1):
        for y in (-1.95, 1.75):
            small_wheel(b, s*.88, y, .37, .26, s)
    b.box((-1.0, 1.0), (-.95, 2.85), (.75, 2.5), 'clean')
    b.box((-.96, .96), (-2.5, 2.8), (.38, .8), 'clean')
    b.extrude([(-2.85, .5), (-2.9, .95), (-2.0, 1.2), (-1.25, 2.05), (-.9, 2.1), (-.9, .5)], -.97, .97, 'clean')
    b.quads([(-.85, -2.02, 1.235), (.85, -2.02, 1.235), (.8, -1.29, 2.05), (-.8, -1.29, 2.05)], 'glass')
    for s in (-1, 1):
        g = [(s*.975, -1.75, 1.3), (s*.975, -1.0, 1.3), (s*.975, -1.0, 1.95), (s*.975, -1.25, 1.95)]
        b.quads(g if s > 0 else g[::-1], 'glass')
        b.box(sorted((s*1.0, s*1.008)), (-.95, 2.85), (1.15, 1.42), 'fascia_red')
        b.box(sorted((s*1.0, s*1.01)), (.5, 1.7), (1.65, 2.2), 'glass')
        b.box(sorted((s*.55, s*.9)), (-2.92, -2.86), (.72, .9), 'lamp')
        b.box(sorted((s*.98, s*1.2)), (-1.85, -1.75), (1.35, 1.65), 'rubber')
    b.box((-.7, .7), (-.9, -.62), (2.5, 2.66), 'fascia_red')
    b.box((-.95, .95), (2.85, 2.87), (.8, 2.4), 'clean')
    b.box((-.02, .02), (2.87, 2.89), (.8, 2.4), 'rubber')
    b.box((-.9, .9), (-2.96, -2.8), (.36, .55), 'rubber')
    b.board('#c8c5ba|#b02d40|AMBULANCIA', (-.7, -2.905, .95), (.7, -2.905, .95), (-.7, -2.6, 1.05))
    b.board('#c8c5ba|#b02d40|HOSPITAL DEL SUR', (1.012, -.6, 1.48), (1.012, 2.4, 1.48), (1.012, -.6, 1.63))
    return b


PIECES = {'library-rock': library, 'river-museum': museum, 'white-landmark': landmark, 'covered-court': sports, 'school-bay': school, 'school-gate': school_gate, 'water-tower': water_tower,
          'hospital-entrance': hospital, 'ambulance': ambulance}
COARSE.update({'library-rock': .8, 'river-museum': 1.1, 'white-landmark': 1.6, 'covered-court': 1.1, 'school-bay': .9, 'school-gate': .8, 'water-tower': .6, 'hospital-entrance': 1.0, 'ambulance': .8})
