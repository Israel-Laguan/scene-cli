"""Plants of the desert, the coastal hills, the dry slopes and the high Andes. See plants.py."""
from math import cos, pi, sin

import numpy as np

from grow import UP, Leaves, bark, cover, noise, rgb, twig_sheet, unit


def column(p, path, radius, ribs, deep, sides, half, shade=1.):
    """A cactus stem with a round top. `half` is the part of the wood picture that it uses."""
    n = len(path)
    size = np.full(n, radius, float)
    size[0] *= .8
    p.tube(path, size, sides, 1, 1.2, (lambda a, m: 1+deep*np.cos(ribs*a)) if p.level < 2 else None, v=half, shade=shade, cap=True)


def spines(p, path, radius, ribs, n, size, cell, tilt=.35, shade=1.):
    """Sprays of spines along the ribs."""
    rng = p.fine
    for _ in range(n):
        a = rng.integers(ribs)*2*pi/ribs
        k = rng.uniform(.03, 1)*(len(path)-1)
        j = min(int(k), len(path)-2)
        at, way = path[j]+(path[j+1]-path[j])*(k-j), unit(path[j+1]-path[j])
        side = unit(np.cross(way, (.3, .95, .1)))
        # As in Plant.tube, the picture starts where the first ring does.
        out = unit(cos(a)*side+sin(a)*np.cross(way, side)+way*rng.normal(.1, tilt))
        long = rng.uniform(.75, 1.25)*size
        p.card(at+out*radius*.95, out, np.cross(out, way)+rng.normal(0, .6, 3), long, long*.8, cell, 0, unit(out+UP*.3), rng.uniform(.8, 1.15)*np.ones(3)*shade, 1)


def spine_sheet(seed, many, tones, wide=.5, thin=.011):
    s = Leaves(seed, 512)
    for _ in range(many):
        s.blade((.5+s.rng.normal(0, .03), .02+abs(s.rng.normal(0, .04))), s.rng.normal(0, wide), s.rng.uniform(.4, .92), thin, s.rng.choice(tones), full=.2)
    return s.image()


def cactus_skin(seed, low, high, size=512):
    rng = np.random.default_rng(seed)
    blotch, grain = noise(rng, size, 1.3, 1, 60), noise(rng, size, .5, 20, 250, 1, 2)
    colour = rgb(low)*(1-blotch[..., None])+rgb(high)*blotch[..., None]
    return colour*(.87+.26*grain[..., None]), .2*grain


def hairy(p):
    """Oreocereus: a low clump of blue-green columns under white spines and wool. 1 m."""
    rng = p.rng
    for i in range(13):
        r, a = .38*((i+.3)/13)**.5, i*2.39996
        high = rng.uniform(.45, 1.0)*(1.05-.9*r)
        path = p.limb((r*cos(a), r*sin(a), -.06), (cos(a)*r*1.3, sin(a)*r*1.3, 1), high, .12, .6, 6)
        wide = rng.uniform(.062, .078)
        column(p, path, wide, 10, .13, 20, (0, 1))
        spines(p, path, wide, 10, (270, 70, 20)[p.level], (.075, .11, .17)[p.level], (0, 1, 0, 1))
        for _ in range((26, 8, 3)[p.level]):  # wool at the top
            b = rng.uniform(0, 2*pi)
            size = (.1, .14, .2)[p.level]
            p.card(path[-1]+np.array([cos(b), sin(b), 0])*wide*.5+UP*.01, (cos(b)*.7, sin(b)*.7, 1), (-sin(b), cos(b), 0), size, size, (0, 1, 0, 1), 0, (cos(b)*.4, sin(b)*.4, 1), 1.2, 1)
    return cactus_skin(81, '#6f8068', '#5d7058'), spine_sheet(81, 60, ['#d8d2c2', '#c4baa6', '#e6e1d4', '#a8967c'], .7, .008)


def sancayo(p):
    """Sancayo, Corryocactus brevistylus: many bright green columns from the base, long spines, and fruits like spiny balls. 2.6 m."""
    rng = p.rng
    for i in range(16):
        r, a = .55*((i+.3)/16)**.5, i*2.39996
        high = rng.uniform(1.4, 2.6)*(1.1-.6*r)
        path = p.limb((r*cos(a), r*sin(a), -.08), (cos(a)*(.25+r), sin(a)*(.25+r), 1), high, .12, .9, 8)
        wide = rng.uniform(.06, .075)
        column(p, path, wide, 7, .22, 21, (0, 1), rng.uniform(.85, 1.1))
        spines(p, path, wide*1.1, 7, (70, 24, 7)[p.level], (.13, .17, .26)[p.level], (0, 1, 0, 1))
        if i % 3 == 0 and p.level < 2:
            b = rng.uniform(0, 2*pi)
            at = path[-2]+np.array([cos(b), sin(b), .3])*.1
            ball = [at+UP*.045*q for q in (-1, -.7, 0, .7, 1)]
            p.tube(ball, np.array([.01, .034, .047, .034, .01]), 8, .3, 1, shade=(1.15, .75, .4))
            spines(p, np.array([at-UP*.03, at+UP*.03]), .04, 8, (30, 8)[p.level], .06, (0, 1, 0, 1), .5, .9)
    return cactus_skin(82, '#7f9648', '#6b823c'), spine_sheet(82, 9, ['#b8a888', '#8f7d60', '#d2c6a8'], .55, .018)


def huarango(p):
    """Huarango or yaro, Acacia macracantha: a thick folded trunk and a wide flat crown, on dry river banks. 5.5 m high, 10 m wide."""
    rng = p.rng
    trunk = p.limb((0, 0, -.2), (.25, .1, 1), 1.5, .3, .3, 8)
    fold = lambda a, m: 1+.16*np.sin(4*a+m*1.8)+.08*np.sin(9*a-m*2)+.7*np.exp(-m/.25)
    p.tube(trunk, np.linspace(.36, .32, len(trunk)), 30, 2, .7, fold, cap=True)
    ends = p.fork(trunk[-1]-UP*.15, 6, (.45, .95), (3.0, 4.0), (.19, .05), 1.0, 6, (.3, 1.1), (1.1, 1.9), (.045, .012), .6, .25, 12, .35)
    heart = np.array([*trunk[-1][:2], 2.6])
    lobes = [np.array([e[-1][0], e[-1][1], 3.0+.42*e[-1][2]+.35*(1-np.hypot(*e[-1][:2])/5)]) for e in ends]
    p.tufts(lobes+[e[-1] for e in ends], 1700, (.85, .85, .28), (.5, .78), heart, (4.6, 4.6, 2.2), .4, .42, .25)
    return bark(83, '#2b241e', '#6e6155', '#82756a', (4, 1.6)), feather_sheet()


def feather_sheet():
    """Four twigs with leaves like feathers made of feathers, and thorns."""
    s = Leaves(83)
    rng = s.rng
    for k in range(4):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.005
        for branch in range(5):
            lean = (branch-2)*.34+rng.normal(0, .05)
            way = np.array([sin(lean), cos(lean)])
            reach = min(.44, .2/max(abs(way[0]), .01))*.92
            start = np.array([x0, y0])
            s.line([start, start+way*reach], .0035, '#5f5142')
            for t in np.linspace(.1, 1, 9):
                side, at = rng.choice((-1, 1)), start+way*(reach-.03)*t
                a, tone = lean+side*rng.uniform(.5, 1.1), rng.choice(['#5d7038', '#6b7f45', '#4f6130', '#7a8a55'])
                tip = np.array([sin(a), cos(a)])
                for u in np.linspace(.2, 1, 7):
                    for q in (-1, 1):
                        s.blade(at+tip*.075*u, a+q*1.1, .03, .0075, tone, full=.5)
    return s.image()


def air_plants(p):
    """One band of Tillandsia, which lives on fog alone: silver rosettes on the sand that they have trapped. 1.8 m long. Put bands side by side across a slope."""
    rng, fine = p.rng, p.fine
    xs, ys = np.linspace(-1.1, 1.1, (25, 13, 7)[p.level]), np.linspace(-.42, .62, (13, 7, 5)[p.level])
    bow = lambda x: -.13*(x/1.0)**2
    high = lambda x, y: np.clip(1-(abs(x)/1.1)**3, 0, 1)*.17*np.where(y < 0, (.5+.5*np.cos(pi*np.clip(y/.42, -1, 0))), np.clip(1-y/.62, 0, 1)**1.4)-.008
    grid = np.array([[(x, y-bow(x), high(x, y)+.006*sin(x*9+y*14)*(0 < y < .5)) for x in xs] for y in ys])
    p.skin(grid, grid[..., :2]/1.5+.5, 'wood')
    n, grow = p.few(62)
    for i in range(n):
        x = -.92+1.84*(i+.5)/n+fine.normal(0, .03)
        y = fine.normal(-.13, .1)*(1-.5*abs(x))
        at, size = np.array([x, y-bow(x), high(x, y)]), fine.uniform(.17, .27)*grow**.8
        blue = fine.uniform(.85, 1.12)
        for q in range((11, 7, 5)[p.level]):
            a, k, rise = q*2.39996+i, fine.integers(3), fine.uniform(.25, 1.3)
            way = np.array([cos(a)*cos(rise), sin(a)*cos(rise), sin(rise)])
            dead = y > -.05 and fine.random() < .45
            p.card(at, way, np.cross(way, (-sin(a), cos(a), 0))+fine.normal(0, .3, 3), size, size*.9, ((k % 2)*.5+.004, (k % 2)*.5+.496, (k//2)*.5+.002, (k//2)*.5+.498), .7, unit(way*.5+UP*.8),
                   np.array([.6, .5, .42]) if dead else np.ones(3)*blue*(.6+.45*sin(rise)), 2)
        if i % 5 == 0 and p.level < 2:
            p.card(at+UP*.03, (fine.normal(0, .2), fine.normal(0, .2), 1), (1, 0, 0), .24, .12, (.504, .996, .502, .998), 0, (0, -.3, 1), 1, 1)
    rng = np.random.default_rng(84)
    grain, ripple = noise(rng, 512, .4, 30, 250), noise(rng, 512, 1.4, 3, 60, 1, 4)
    return ((rgb('#b39a78')*(.85+.15*ripple+.15*grain)[..., None], .3*ripple+.1*grain), tillandsia_sheet())


def tillandsia_sheet():
    """Three sprays of thin curled silver leaves, and one violet flower spike."""
    s = Leaves(84, 1024)
    rng = s.rng
    for k in range(3):
        for _ in range(24):
            s.blade(((k % 2)*.5+.25+rng.normal(0, .012), (k//2)*.5+.005), rng.normal(0, .48), rng.uniform(.22, .42), .02, rng.choice(['#a3a594', '#b3b4a4', '#8e9180', '#c0bfb0', '#98958a']), rng.normal(0, .55), .15)
    s.line([(.75, .505), (.75, .9)], .012, '#8f7f74')
    for t in np.linspace(.35, 1, 15):
        s.blade((.75, .505+.36*t), rng.choice((-1, 1))*rng.uniform(.2, .6), .1, .034, rng.choice(['#7d4f72', '#93648a', '#6a3f60']))
    return s.image()


def lomas(p):
    """A patch of Nolana in flower, as on the coastal hills from June to October. About 1.6 m wide and ankle high."""
    rng = p.fine
    n, grow = p.few(330)
    for i in range(n):
        r, a = .8*rng.uniform(0, 1)**.6, rng.uniform(0, 2*pi)
        r *= 1+.25*sin(3*a+1)
        at, k = np.array([r*cos(a), r*sin(a), .0]), rng.integers(4)
        size = rng.uniform(.17, .27)*grow
        way = unit((rng.normal(0, 1), rng.normal(0, 1), rng.uniform(.3, 1.4)))
        cell = ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498)
        p.card(at, way, np.cross(way, np.cross(UP, way))+rng.normal(0, .3, 3), size, size, cell, .5, unit(way*.3+UP), rng.uniform(.8, 1.1)*(1.0-.25*r), 2)
    return None, twig_sheet(85, ['#6d7f45', '#7c8d55', '#5e7038', '#8c9a68'], '#9aa67c', '#7a7050', .06, .032, 6, 1024, (['#8d7cb8', '#a294c8', '#7a68a8'], .038, .85, (0, 1, 3)))


def quenua(p):
    """Queñua, Polylepis rugulosa: the small twisted tree of the high slopes, with red bark that peels. 3.5 m. Leave 3 to 5 m between trees."""
    rng = p.rng
    ends = []
    for i in range(4):
        a = i*2*pi/4+rng.uniform(-.4, .4)
        stem = p.limb((cos(a)*.14, sin(a)*.14, -.15), (cos(a)*.75, sin(a)*.75, 1), rng.uniform(1.3, 1.8), .75, .7, 8)
        p.tube(stem, np.linspace(.13, .09, len(stem)), 14, 1, .9, lambda q, m: 1+.14*np.sin(3*q+m*3)+.5*np.exp(-m/.15), cap=True)
        ends += p.fork(stem[-1]-UP*.05, 3, (.5, 1.5), (.7, 1.1), (.075, .03), 1.2, 4, (.3, 1.3), (.4, .7), (.025, .008), .7, .3, 8)
    heart = np.array([0, 0, 2.3])
    p.tufts([e[-1] for e in ends], 1250, (.34, .34, .24), (.22, .36), heart, (1.9, 1.9, 1.2), .3, .34, .3)
    return bark(86, '#5a2c20', '#a8644a', '#c48a6c', (6, 2.5)), twig_sheet(86, ['#465429', '#526034', '#3b4823', '#606f40'], '#858c66', '#7a4f3c', .075, .034, 7)


def tola(p):
    """Tola, Parastrephia: the round dark resinous shrub of the high plain, with small yellow heads. 0.9 m."""
    rng, lobes = p.rng, []
    for i in range(22):
        a, t = i*2.39996, (i+.5)/22
        rise = 1.5-1.35*t
        tip = np.array([cos(a)*cos(rise)*.48, sin(a)*cos(rise)*.48, .1+sin(rise)*.55])*rng.uniform(.85, 1.1)
        p.tube([(cos(a)*.03, sin(a)*.03, -.05), tip*(.45, .45, .5), tip], (.016, .01, .004), 5, 1, 1)
        lobes.append(tip)
    p.tufts(lobes, 760, (.15, .15, .14), (.13, .2), np.array([0, 0, .2]), (.62, .62, .6), .1, .32, .8, .03)
    return bark(87, '#3a322a', '#85796a', '#988c7c', (4, 2), 512), twig_sheet(87, ['#48562e', '#556438', '#3c4926', '#647244'], '#7c8658', '#6a5c40', .034, .012, 15, 1024, (['#c8a83c', '#b8962e', '#d6bc5c'], .012, .75, (0, 2)), .55)


def ichu_sheet():
    """Four sprays of dry grass, with seed heads in two."""
    s = Leaves(88, 1024)
    rng = s.rng
    for k in range(4):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.003
        for _ in range(60):
            lean = rng.normal(0, .2)
            s.blade((x0+rng.normal(0, .02), y0), lean, rng.uniform(.25, .46), .0055, rng.choice(['#b8a268', '#c9b47c', '#a38d55', '#8f8a52', '#d6c593']), lean*rng.uniform(.3, 1.5), .2)
        if k % 2:
            for _ in range(7):
                lean = rng.normal(0, .14)
                for t in np.linspace(.68, 1, 12):
                    s.blade((x0+sin(lean)*.45*t, y0+cos(lean)*.45*t), lean+rng.normal(0, .4), .03, .005, '#d9caa0')
    return s.image()


def ichu(p):
    """Ichu, Jarava ichu: a tuft of hard yellow grass. 0.75 m. Leave 0.5 to 1.5 m of bare ground between tufts."""
    rng = p.fine
    n, grow = p.few(54)
    for i in range(n):
        a, t, k = i*2.39996, (i+.5)/n, rng.integers(4)
        rise = 1.5-.95*t
        way = np.array([cos(a)*cos(rise), sin(a)*cos(rise), sin(rise)])
        size = rng.uniform(.62, .8)*(1-.25*t)
        steps = max(1, 3 >> p.level)
        tone = np.linspace(.45, 1.1, steps+1)[:, None, None]*np.ones((1, 2, 3))*rng.uniform(.88, 1.12)
        cell = ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498)
        p.card((cos(a)*.09*t, sin(a)*.09*t, -.03), way, (-sin(a)*.4+cos(a), cos(a)*.4+sin(a), 0), size, size*.55*grow, cell, .35, unit(way+UP*.4), tone, 3)
    return None, ichu_sheet()


def yareta(p):
    """Yareta, Azorella compacta: a hard bright green cushion of tiny rosettes, hundreds of years old. 1.7 m wide and 0.75 m high."""
    rng = p.rng
    rows, cols = [(44, 72), (20, 34), (9, 16)][p.level]
    balls = [(0, 0, .0, .62)]+[(cos(a)*r, sin(a)*r, rng.uniform(.0, .12), s) for a, r, s in zip(np.arange(11)*2.39996, rng.uniform(.3, .58, 11), rng.uniform(.26, .42, 11))]
    a, b = np.meshgrid(np.linspace(0, 2*pi, cols+1), np.linspace(pi/2, -.25, rows+1))
    way = np.stack([np.cos(a)*np.cos(b), np.sin(a)*np.cos(b), np.sin(b)], -1)
    # How far each direction goes through round lumps that melt together.
    far = np.zeros(a.shape)
    for x, y, z, s in balls:
        q = way@np.array([x, y, z])
        d = q*q-(x*x+y*y+z*z)+s*s
        far = np.maximum(far, np.where(d > 0, q+np.sqrt(np.maximum(d, 0)), 0))
    wrap = far[:, :-1]
    for _ in range((3, 1, 0)[p.level]):
        padded = np.pad(np.pad(wrap, ((0, 0), (1, 1)), 'wrap'), ((1, 1), (0, 0)), 'edge')
        wrap = (padded[:-2, 1:-1]+padded[2:, 1:-1]+padded[1:-1, :-2]+padded[1:-1, 2:]+2*wrap)/6
    wrap[0] = wrap[0].mean()
    far = np.concatenate([wrap, wrap[:, :1]], 1)
    grid = way*far[..., None]*(1, 1, .92)
    dark = np.clip(.5+.9*np.clip(grid[..., 2], 0, .6), 0, 1.1)
    # The dead parts at the foot are brown.
    brown = np.clip(1.3-grid[..., 2]/.12+.8*np.sin(a*3+1)*np.sin(a*5), 0, 1)[..., None]
    shade = dark[..., None]*(1-brown+brown*np.array([.95, .62, .62]))
    uv = np.stack([a/(2*pi)*4, np.sin(b)*-1.2], -1)
    p.skin(grid[:, ::-1], uv[:, ::-1], 'wood', shade=shade[:, ::-1], closed=True)
    return cover(89, ['#8a9138', '#99a044', '#7a8230', '#a8ac55'], '#4a5222', .016, .012, 15000), None


PLANTS = {'huarango': (huarango, 1), 'air-plant-band': (air_plants, 2), 'lomas-flowers': (lomas, 3), 'hairy-cactus': (hairy, 4), 'sancayo-cactus': (sancayo, 5),
          'quenua-tree': (quenua, 6), 'tola-shrub': (tola, 7), 'ichu-grass': (ichu, 8), 'yareta-cushion': (yareta, 9)}
