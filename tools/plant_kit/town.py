"""Plants of streets, plazas, houses and windbreaks. See plants.py."""
from functools import partial
from math import cos, pi, sin

import numpy as np

from grow import UP, Leaves, bark, cover, noise, rgb, twig_sheet, unit
from plants import frond, molle, palm_sheet, palm_wood


def hedge(p):
    """Three metres of a clipped hedge, to put in a row. 0.6 m deep and 0.9 m high, with a few holes that show the twigs."""
    rng, fine = p.rng, p.fine
    turn = np.linspace(0, 2*pi, (41, 21, 13)[p.level])
    # A box with round corners, seen from its end.
    c, s = np.cos(turn), np.sin(turn)
    r = (abs(c)**8+abs(s)**8)**(-1/8)
    wave = rng.uniform(0, 6, 4)
    rows, uv = [], []
    way = np.r_[0, np.cumsum(np.hypot(np.diff(c*r*.3), np.diff(s*r*.46)))]
    way *= 2/way[-1]
    for x in [(-1.5, .02), (-1.5, .97), *((q, 1) for q in np.linspace(-1.47, 1.47, (30, 12, 2)[p.level])), (1.5, .97), (1.5, .02)]:
        bump = 1+.018*np.sin(3*x[0]+2*turn+wave[0])*(abs(x[0]) < 1.4)+.012*np.sin(9*x[0]-3*turn)*(abs(x[0]) < 1.4)
        rows.append(np.stack([np.full_like(turn, x[0]), c*r*.3*x[1]*bump, .45+s*r*.46*x[1]*bump], 1))
        uv.append(np.stack([way, np.full_like(turn, x[0]/1.5+(1-x[1])*.3)], 1))
    shade = np.clip(np.array(rows)[..., 2:]/.9, 0, 1)*.45+.62
    p.skin(rows, uv, 'wood', shade=np.repeat(shade, 3, 2), closed=True)
    n, grow = p.few(420)
    for _ in range(n):
        a, x, k = fine.uniform(0, 2*pi), fine.uniform(-1.45, 1.45), fine.integers(4)
        q = (abs(cos(a))**8+abs(sin(a))**8)**(-1/8)
        at = np.array([x, cos(a)*q*.285, .45+sin(a)*q*.44])
        if at[2] < .06:
            continue
        out = unit((0, cos(a)**5, sin(a)**5))
        size = fine.uniform(.08, .13)*grow
        p.card(at, out+fine.normal(0, .5, 3), fine.normal(0, 1, 3), size, size, ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498), 0, unit(out+UP*.3), fine.uniform(.75, 1.1), 1)
    tones = ['#566a2e', '#64783a', '#485a26', '#72854a']
    return cover(71, tones, '#1d2212', .03, .02, 5200, '#6b5a3c'), twig_sheet(71, tones, '#7f9058', '#5a4a32', .07, .045, 7, 1024)


def bougainvillea(p):
    """Bougainvillea on a wall. The wall is the plane y = 0 and the plant grows in front of it, 3.4 m wide and 3.4 m high."""
    rng = p.rng
    lobes = []
    for i in range(7):
        lean = (i-3)*.16+rng.normal(0, .05)
        stem = p.limb((rng.normal(0, .08), -.14, -.1), (lean, -.02, 1), rng.uniform(2.3, 2.9), .25, .1, 8)
        stem[:, 1] = np.clip(stem[:, 1], -.24, -.06)
        p.tube(stem, np.linspace(.035, .01, len(stem)), 7, 1, .8, lambda a, m: 1+.12*np.sin(3*a+m*6))
        for q in stem[len(stem)//3:]:
            lobes.append(np.array([q[0]*1.15, -.25, q[2]]))
            lobes.append(np.array([q[0]*1.35+rng.normal(0, .2), -.34, q[2]+rng.uniform(-.1, .4)]))
    for a, r in zip(rng.uniform(0, 2*pi, 26), rng.uniform(0, 1, 26)**.5):
        lobes.append(np.array([1.35*r*cos(a), -.3, 2.0+1.15*r*sin(a)]))
    p.tufts(lobes, 760, (.34, .14, .34), (.34, .52), np.array([0, .1, 1.7]), (1.7, .6, 1.8), 1.5, .5, .15)
    for part in p.parts['leaf']:  # nothing goes through the wall
        part[0][:, 1] = np.minimum(part[0][:, 1], -.02)
    return bark(72, '#4a3f33', '#8f806b', '#a39580', (4, 2), 512), bougainvillea_sheet()


def bougainvillea_sheet():
    """Two twigs full of bright bracts, and two with more leaves."""
    s = Leaves(72)
    rng = s.rng
    for k in range(4):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.005
        for branch in range(6):
            lean = (branch-2.5)*.27+rng.normal(0, .05)
            way = np.array([sin(lean), cos(lean)])
            reach = min(.44, .2/max(abs(way[0]), .01))*rng.uniform(.8, .95)
            s.line([(x0, y0), np.array([x0, y0])+way*reach], .0025, '#6d5a3c')
            for t in np.linspace(.12, 1, 11):
                at = np.array([x0, y0])+way*(reach-.02)*t
                if rng.random() < (.72 if k in (0, 3) else .2)*(.3+t):
                    tone = rng.choice(['#a8326e', '#b8447f', '#94265c', '#c45c92'])
                    for petal in range(3):
                        s.blade(at, lean+petal*2*pi/3+rng.normal(0, .3), .038, .032, tone, full=.55)
                else:
                    for q in (-1, 1):
                        s.blade(at, lean+q*rng.uniform(.5, 1.1), .045, .024, rng.choice(['#55702f', '#64803a', '#476026']), full=.4)
    return s.image()


def date_palm(p):
    """Date palm, Phoenix dactylifera: thinner and greyer than the Canary palm, with stiff fronds and orange fruit. 10 m."""
    rng = p.rng
    high, rise = 7.8, .2
    z = np.arange(-.15, high+.01, rise/2 if p.level < 1 else (.8 if p.level < 2 else 2.6))
    path = np.stack([.3*np.sin(z/high*1.2), 0*z, z], 1)
    bases = lambda a, m: 1.06-.14*np.clip(1-2*np.minimum(*(abs(np.mod(a*6/2/pi+s*m/rise+.5, 1)-.5) for s in (1, -1))), 0, 1)
    p.tube(path, .2+.1*np.exp(-np.maximum(z, 0)/.3)+.07*np.exp(-((z-high+.1)/.5)**2), 24, .75, .625, bases if p.level < 1 else None)
    top, n = path[-1], (56, 36, 22)[p.level]
    for i in range(n):
        t, a = (i+.5)/n, i*2.39996+rng.normal(0, .1)
        up = 1.4-1.75*t
        frond(p, top+np.array([cos(a), sin(a), 0])*.2*t**.5+UP*(.2-.35*t), (cos(a)*cos(up), sin(a)*cos(up), sin(up)), rng.uniform(3.1, 3.7)*(.75+.25*min(1, t*3)), .75+.35*t, False,
              np.array([1.1, 1.1, 1.12])*(.74+.32*(1-t)**.5), .46*(1, 1.15, 1.45)[p.level])
    for i in range((12, 8, 5)[p.level]):
        a = i*2.39996+.7
        frond(p, top+np.array([cos(a), sin(a), 0])*.22-UP*rng.uniform(.2, .5), (cos(a), sin(a), -.9), rng.uniform(1.6, 2.3), 1.3, True, .85, .34)
    if p.level < 2:
        for i in range(5):
            a = i*2*pi/5+.4
            stalk = p.limb(top+np.array([cos(a), sin(a), 0])*.2, (cos(a), sin(a), .15), 1.1, .1, -2.4, 6)
            p.tube(stalk, .018, 4, .2, .2, shade=(1.5, 1.1, .5))
            for _ in range(5 if p.level else 9):
                q = stalk[-1]+rng.normal(0, .07, 3)
                strand = [stalk[-2], (stalk[-2]+q)/2+UP*.03, q-UP*rng.uniform(.25, .5)]
                p.tube(strand, (.02, .03, .018), 5, .3, 1, shade=(1.6, .85, .3))
    return palm_wood(), palm_sheet(('#66744f', '#72805a', '#586645', '#7f8b66'))


def fan_sheet():
    """Left a green fan and right a dry one. The stalk comes in at the top."""
    s = Leaves(74)
    rng = s.rng
    for k, tones in enumerate((['#6d8240', '#7b904b', '#5f7436', '#899a58'], ['#a88c5c', '#94794c', '#bda274', '#7f6740'])):
        root = np.array([k*.5+.25, .2])
        s.line([(root[0], .0), root], .012, '#9a9450' if not k else '#a07c48')
        for i, lean in enumerate(np.linspace(-2.25, 2.25, 58)):
            long = .235/max(abs(sin(lean)), .5)*rng.uniform(.85, 1) if abs(lean) < pi/2 else .22*rng.uniform(.75, .95)
            long = min(long, .33)
            s.blade(root, lean+rng.normal(0, .015+.05*k), long, .019, rng.choice(tones), rng.normal(0, .06+.15*k), .55, '#a5ad68' if i % 3 == 0 and not k else None)
    return s.image()


def fan_palm(p):
    """Mexican fan palm, Washingtonia robusta: a very tall thin trunk, a small round crown and a skirt of dry fans. 17 m."""
    rng = p.rng
    high = 15.2
    z = np.linspace(-.2, high, (70, 14, 5)[p.level])
    path = np.stack([.45*np.sin(z/high*1.7), .15*np.sin(z/high*3), z], 1)
    p.tube(path, .15+.25*np.exp(-np.maximum(z, 0)/.55)+.04*(1-z/high), 16, 1, .6, lambda a, m: 1+.025*np.sin(m*40)+.02*np.sin(3*a+m))
    top = path[-1]

    def fan(a, rise, stalk, size, dry, shade):
        way = unit((cos(a)*cos(rise), sin(a)*cos(rise), sin(rise)))
        side = np.array([-sin(a), cos(a), 0])
        face = unit(np.cross(side, way))*(1 if sin(rise) > -.2 else -1)
        end = top+way*stalk+UP*rng.uniform(-.25, .1)
        if p.level < 2:
            p.tube([top, (top+end)/2+UP*.05, end], (.03, .022, .018), 4, .2, .2, shade=(.9, .95, .5) if not dry else (1.2, .9, .6))
        u = .5*dry
        long = unit(way-UP*(.35 if not dry else .8))
        grid, uv = [], []
        for i in range(3):
            f = i/2
            fold = np.array([.22, 0, .22])*size*f
            mid = end+long*size*f*1.0-UP*.35*size*f*f
            grid.append([mid-side*size*.55+face*fold[0], mid, mid+side*size*.55+face*fold[2]])
            uv.append([(u+.004, .04+.95*f*.56), (u+.25, .04+.95*f*.56), (u+.496, .04+.95*f*.56)])
        p.skin(grid, uv, 'leaf', unit(face*.5+way*.6+UP*.35), np.ones(3)*shade)
    n = (48, 30, 17)[p.level]
    for i in range(n):
        t = (i+.5)/n
        fan(i*2.39996+rng.normal(0, .1), 1.4-2.1*t, rng.uniform(.85, 1.25), rng.uniform(1.15, 1.4)*(1, 1.12, 1.35)[p.level], 0, (.72+.4*(1-t))*rng.uniform(.9, 1.1))
    for i in range((44, 22, 10)[p.level]):
        t = (i+.5)/(44, 22, 10)[p.level]
        a = i*2.39996+.3
        top = path[-1]-UP*(.2+1.9*t)
        fan(a, -1.15-.2*rng.random(), rng.uniform(.35, .5), rng.uniform(.8, 1.05)*(1, 1.3, 1.7)[p.level], 1, rng.uniform(.65, .95))
    return bark(75, '#5d5146', '#94887a', '#a59a8b', (.35, .5), 1024), fan_sheet()


def casuarina_sheet():
    """Four hanging sprays of thin green needles."""
    s = Leaves(76)
    rng = s.rng
    for k in range(4):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.005
        for _ in range(11):
            lean = rng.normal(0, .45)
            way = np.array([sin(lean), cos(lean)])
            reach = min(.4, .2/max(abs(way[0]), .01))*rng.uniform(.5, .95)
            start = np.array([x0, y0])
            s.line([start, start+way*reach], .0028, '#6b5a42')
            for t in rng.uniform(.1, 1, 24):
                s.blade(start+way*reach*t, lean+rng.choice((-1, 1))*rng.uniform(.15, .6), rng.uniform(.06, .105)*(1 if y0+(reach*t+.1) < y0+.49 else .4), .0026, rng.choice(['#5a6b42', '#66774b', '#4d5d38', '#738357']), rng.normal(0, .25))
    return s.image()


def casuarina(p):
    """Casuarina: the tall dark windbreak tree with needles, which looks like a soft pine. 17 m. Rows 3 to 4 m apart."""
    rng = p.rng
    trunk = p.limb((0, 0, -.2), (.02, 0, 1), 16, .05, .1, 16)
    p.tube(trunk, np.linspace(.3, .03, len(trunk))*(1+.5*np.exp(-np.arange(len(trunk))*2.)), 16, 2, .7, lambda a, m: 1+.06*np.sin(4*a+m))
    lobes = []
    for i in range(64):
        t = .13+.85*(i/64)
        at = trunk[min(int(t*(len(trunk)-1)), len(trunk)-1)]+UP*0
        at = np.array([np.interp(t*16, trunk[:, 2], trunk[:, 0]), np.interp(t*16, trunk[:, 2], trunk[:, 1]), t*16])
        a, long = i*2.39996, (3.1*min(1, (t-.05)*4)*(1-t)**.7+.12)*rng.uniform(.75, 1.15)
        arm = p.limb(at, (cos(a), sin(a), .75), long, .3, .1, 5)
        if p.level < 2 or i % 3 == 0:
            p.tube(arm, np.linspace(.05*(1-t)+.02, .01, len(arm)), 6, 1, .7)
        lobes += list(arm[1:])*2+[arm[-1]]*2
    heart = np.array([0, 0, 7.])
    rng = p.fine
    n, grow = p.few(1900)
    for _ in range(n):
        q = lobes[rng.integers(len(lobes))]
        root = q+rng.normal(0, .24, 3)
        out = unit((root-heart)*(1, 1, .12)+rng.normal(0, .3, 3))
        k, size = rng.integers(4), rng.uniform(.8, 1.25)*grow*(1-.45*np.clip(root[2]/16, 0, 1)**3)
        depth = np.clip(np.hypot(*root[:2])/2.4, .25, 1)
        p.card(root, out*.8+rng.normal(0, .35, 3)-UP*.15, unit(out+rng.normal(0, .6, 3)), size, size, ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498),
               .9, unit(out+UP*.35), rng.uniform(.85, 1.12)*(.42+.6*depth), 2)
    return bark(77, '#33291f', '#75675a', '#8a7c6c', (6, 2)), casuarina_sheet()


def eucalyptus_sheet():
    """Four hanging twigs with long curved leaves."""
    s = Leaves(78)
    rng = s.rng
    for k in range(4):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.005
        for branch in range(6):
            lean = (branch-2.5)*.22+rng.normal(0, .06)
            way = np.array([sin(lean), cos(lean)])
            reach = min(.38, .17/max(abs(way[0]), .01))*rng.uniform(.75, .95)
            s.line([(x0, y0), np.array([x0, y0])+way*reach], .0025, '#8a6a48')
            for t in np.linspace(.15, 1, 9):
                side = rng.choice((-1, 1))
                s.blade(np.array([x0, y0])+way*reach*t, lean*.6+side*rng.uniform(.1, .7), rng.uniform(.085, .125), .0165, rng.choice(['#65774f', '#73855c', '#57693f', '#8a9870', '#94805a']), -side*rng.uniform(.1, .7), .35)
    return s.image()


def eucalyptus(p):
    """Eucalyptus, as at field edges: a pale trunk that sheds its bark, and an open crown in clumps high up. 17 m."""
    rng = p.rng
    trunk = p.limb((0, 0, -.2), (.06, .03, 1), 6.5, .1, .1, 12)
    p.tube(trunk, np.linspace(.36, .24, len(trunk))*(1+.45*np.exp(-np.arange(len(trunk))*1.5)), 20, 2, .5, lambda a, m: 1+.05*np.sin(3*a+m*.8), cap=True)
    ends = p.fork(trunk[-1]-UP*.25, 5, (1.9, 4.6), (4.6, 8.4), (.2, .06), 1.3, 6, (.4, 2.0), (1.5, 2.7), (.06, .018), .35, .3, 12, .3)
    for i, t in enumerate((.55, .68, .82)):
        a = i*2.4
        arm = p.limb(trunk[round(t*(len(trunk)-1))], (cos(a), sin(a), 1.3), 2.4, .4, .2, 6)
        p.tube(arm, np.linspace(.09, .03, len(arm)), 8, 1, .5)
        ends.append(arm[len(arm)//2:])
    heart = np.array([*trunk[-1][:2], 11])
    p.tufts([e[-1] for e in ends]+[e[len(e)//2] for e in ends], 1900, (.95, .95, .7), (.8, 1.25), heart, (4.5, 4.5, 5), 1.3, .5, -.5)
    rng = np.random.default_rng(79)
    size = 1024
    patch, fine = noise(rng, size, 1.5, 1, 40, 1, 2.5), noise(rng, size, .8, 10, 400, 1, 5)
    colour = rgb('#b3aa98')*(1-.5*patch[..., None])+rgb('#8d8f7c')*.5*patch[..., None]
    strip = np.clip((noise(rng, size, 1.4, 3, 90, 1, 9)-.8)/.06, 0, 1)
    colour = colour*(1-strip[..., None])+rgb('#8a5f42')*strip[..., None]
    return (colour*(.9+.2*fine[..., None]), .25*strip+.12*fine), eucalyptus_sheet()


PLANTS = {'clipped-hedge': (hedge, 1), 'bougainvillea': (bougainvillea, 2), 'date-palm': (date_palm, 3), 'fan-palm': (fan_palm, 4),
          'molle-young': (partial(molle, k=.52, thick=.32, leaves=520), 15), 'molle-old': (partial(molle, k=1.45, thick=2.1, leaves=2300), 22),
          'casuarina': (casuarina, 5), 'eucalyptus': (eucalyptus, 6)}
