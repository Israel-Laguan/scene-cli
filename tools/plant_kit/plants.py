"""Plants of the valley between the city and Vieja Las Flores, as GLB files with two simpler versions for a distance.

Sizes follow the reference about Tacna that lists its sources. Every texture is drawn here from numbers, no photo goes in.
Needs numpy, scipy and pillow. From the repository root:
    python tools/plant_kit/plants.py target/plant_kit [NAME...]

z is up while a plant grows here, and y is up in the file. The origin is where the plant leaves the ground. Units are metres.
"""
import io
import json
from math import cos, pi, sin
from pathlib import Path
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

LEVELS = 3
UP = np.array([0., 0, 1])


def rgb(text):
    return np.array([int(text[i:i+2], 16) for i in (1, 3, 5)], float)


def unit(v):
    v = np.asarray(v, float)
    return v/np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Plant:
    """Triangles of two materials: `wood`, which is solid, and `leaf`, whose picture has holes."""
    def __init__(self, seed, level):
        self.rng, self.level = np.random.default_rng(seed), level
        # Leaves draw from their own numbers, so that every version has the same branches.
        self.fine = np.random.default_rng(seed+100)
        self.parts = {'wood': [], 'leaf': []}

    def skin(self, grid, uv, kind, normals=None, shade=1., closed=False):
        """A sheet through a grid of points. `closed` joins the last column to the first."""
        grid, uv = np.asarray(grid, float), np.asarray(uv, float)
        rows, cols = grid.shape[:2]
        if normals is None:
            across = np.roll(grid[:, :-1], -1, 1)-np.roll(grid[:, :-1], 1, 1) if closed else np.gradient(grid, axis=1)
            if closed:
                across = np.concatenate([across, across[:, :1]], 1)
            normals = unit(np.cross(across, np.gradient(grid, axis=0)))
        i = np.arange(rows*cols).reshape(rows, cols)
        a, b, c, d = (q.ravel() for q in (i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]))
        shade = np.broadcast_to(np.asarray(shade, float), (rows, cols, 3)) if np.ndim(shade) else np.full((rows, cols, 3), shade)
        faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
        p = grid.reshape(-1, 3)
        faces = faces[np.linalg.norm(np.cross(p[faces[:, 1]]-p[faces[:, 0]], p[faces[:, 2]]-p[faces[:, 0]]), axis=1) > 1e-9]
        # The front of each triangle is the side that its light comes from.
        normals = np.broadcast_to(normals, grid.shape).reshape(-1, 3)
        front = np.cross(p[faces[:, 1]]-p[faces[:, 0]], p[faces[:, 2]]-p[faces[:, 0]])
        back = (front*normals[faces].sum(1)).sum(1) < 0
        faces[back] = faces[back][:, ::-1]
        self.parts[kind].append((p, normals, uv.reshape(-1, 2), shade.reshape(-1, 3), faces))

    def tube(self, path, radius, sides=8, turn=1, per_metre=1., bump=None, v=(0., 1.), shade=1., cap=False):
        """A limb along `path`. `turn` is how often the picture goes round it. `bump(angle, metres)` scales the radius."""
        path = np.asarray(path, float)
        sides = max(3, sides >> self.level)
        radius = np.broadcast_to(radius, len(path))
        if cap:
            way = unit(path[-1]-path[-2])*radius[-1]
            path = np.concatenate([path, path[-1]+way*np.array([[.5], [.85], [1.]])])
            radius = np.r_[radius, radius[-1]*np.array([.86, .5, .02])]
        along = unit(np.gradient(path, axis=0))
        side = unit(np.cross(along[0], [.31, .95, .1]))
        rings, metres = [], np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
        angle = np.linspace(0, 2*pi, sides+1)
        for p, t, r, m in zip(path, along, radius, metres):
            side = unit(side-t*(side@t))
            size = r*(bump(angle, m) if bump else np.ones(sides+1))
            rings.append(p+size[:, None]*(np.cos(angle)[:, None]*side+np.sin(angle)[:, None]*np.cross(t, side)))
        u = np.linspace(0, turn, sides+1)
        uv = np.stack(np.broadcast_arrays(u[None], metres[:, None]*per_metre), -1)
        uv[..., 0] = v[0]+uv[..., 0]*(v[1]-v[0])
        self.skin(rings, uv, 'wood', shade=shade, closed=True)

    def limb(self, start, way, length, wander=.25, lift=0., steps=6):
        """A crooked path. `lift` bends it up, or down if negative."""
        points, way = [np.asarray(start, float)], unit(way)
        for _ in range(steps):
            way = unit(way+self.rng.normal(0, wander, 3)*(6/steps)**.5/2+UP*lift/steps)
            points.append(points[-1]+way*length/steps)
        return self.fewer(np.array(points))

    def fewer(self, points):
        """The same curve with fewer points at a distance."""
        n = max(2, (len(points)-1 >> self.level)+1)
        return points[np.round(np.linspace(0, len(points)-1, n)).astype(int)]

    def card(self, root, way, face, length, width, cell, droop=0., normal=None, shade=1., steps=2):
        """A strip with a leafy twig. `cell` is its place in the picture: u0, u1, v at the root, v at the tip."""
        steps = max(1, steps >> self.level)
        way, rows, point = unit(way), [], np.asarray(root, float)
        side = unit(np.cross(way, face))
        for i in range(steps+1):
            rows.append([point-side*width/2, point+side*width/2])
            way = unit(way-UP*droop/steps)
            point = point+way*length/steps
        u0, u1, v0, v1 = cell
        uv = [[(u0, v0+(v1-v0)*i/steps), (u1, v0+(v1-v0)*i/steps)] for i in range(steps+1)]
        grid = np.array(rows)
        if normal is None:
            normal = face
        seen = np.cross(grid[0, 1]-grid[0, 0], grid[1, 0]-grid[0, 0])
        if seen@np.asarray(normal) < 0:
            grid, uv = grid[:, ::-1], [r[::-1] for r in uv]
        self.skin(grid, uv, 'leaf', normals=unit(normal), shade=shade)

    def few(self, n):
        """How many leaves are left at this level, and how much larger they are."""
        return max(1, round(n*(1, .42, .15)[self.level])), (1, 1.4, 2.1)[self.level]

    def sphere(self):
        return unit(self.fine.normal(size=3))


# Pictures.

def noise(rng, size, power, low, high, sx=1., sy=1.):
    """An even spread of values from 0 to 1 that repeats at the edges."""
    f = np.fft.fftfreq(size)*size
    r = np.hypot(f[None]*sx, f[:, None]*sy)
    wave = np.fft.fft2(rng.standard_normal((size, size)))*np.where((r >= low) & (r <= high), np.where(r == 0, 1, r)**-power, 0)
    out = np.fft.ifft2(wave).real
    return (np.argsort(np.argsort(out, axis=None))/out.size).reshape(out.shape)


def bark(seed, dark, light, flake, plates=(5, 1.6), size=1024):
    """Long plates with dark gaps between them. Returns the colour and the height."""
    rng = np.random.default_rng(seed)
    long = noise(rng, size, 1.3, 2, 90, 1, plates[0])
    short = noise(rng, size, 1.2, 4, 200, 1, plates[1])
    grain = noise(rng, size, .4, 50, 500, 1, 3)
    gap = np.clip(1-abs(long-.5)/.13, 0, 1)**1.5
    height = (1-gap)*.75+.2*short+.05*grain
    t = np.clip(height, 0, 1)[..., None]
    colour = rgb(dark)*(1-t)+rgb(light)*t
    patch = np.clip((noise(rng, size, 1.4, 1, 30)-.62)/.1, 0, 1)[..., None]*t
    colour = colour*(1-.6*patch)+rgb(flake)*.6*patch
    return colour*(.86+.28*grain[..., None]), height


def relief(height, strength):
    dx = (np.roll(height, -1, 1)-np.roll(height, 1, 1))*strength
    dy = (np.roll(height, -1, 0)-np.roll(height, 1, 0))*strength
    n = unit(np.stack([-dx, dy, np.ones_like(dx)], -1))
    return Image.fromarray(np.uint8((n*.5+.5)*255))


class Leaves:
    """Draws leaves at twice their size on a clear sheet. Sizes are parts of the sheet's side."""
    def __init__(self, seed, size=2048):
        self.size, self.big = size, size*2
        self.rng = np.random.default_rng(seed)
        self.sheet = Image.new('RGBA', (self.big, self.big))
        self.draw = ImageDraw.Draw(self.sheet)

    def tone(self, colour, spread=.14):
        return tuple(int(c) for c in np.clip(rgb(colour)*self.rng.normal(1, spread)+self.rng.normal(0, 5, 3), 0, 255))+(255,)

    def line(self, points, width, colour):
        self.draw.line([tuple(p) for p in np.asarray(points)*self.big], fill=self.tone(colour, .05), width=max(2, round(width*self.big)), joint='curve')

    def blade(self, root, angle, length, width, colour, bend=0., full=.4, rib=None):
        """A leaf that is widest at `full` of its length. The angle counts from straight down the sheet."""
        t = np.linspace(0, 1, 9)
        a = angle+bend*t
        step = length/8
        mid = np.array(root)+np.r_[[[0, 0]], np.cumsum(np.stack([np.sin(a), np.cos(a)], 1)[:-1]*step, 0)]
        half = width/2*np.sin(pi*t**(np.log(.5)/np.log(full)))[:, None]**.8
        side = np.stack([np.cos(a), -np.sin(a)], 1)
        edge = np.concatenate([mid+side*half, (mid-side*half)[::-1]])
        self.draw.polygon([tuple(p) for p in edge*self.big], fill=self.tone(colour))
        if rib:
            self.line(mid[:-1], width*.1, rib)

    def image(self):
        """Clear texels take the colour of the nearest leaf, so no edge shows a dark line from afar."""
        a = np.array(self.sheet.resize((self.size, self.size), Image.LANCZOS))
        solid = a[..., 3] > 200
        near = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
        a[..., :3] = a[..., :3][tuple(near)]
        return Image.fromarray(a)


# The plants. Each returns its wood picture and its leaf picture, and fills the Plant.

def molle_sheet():
    """Four hanging sprays with leaves like feathers. Two have berries."""
    s = Leaves(1)
    rng = s.rng
    for k in range(4):
        for stem in range(3):
            x = (k+.5+(stem-1)*.24)/4
            ys = np.linspace(.0, rng.uniform(.72, .9), 12)
            xs = x+np.cumsum(rng.normal(0, .0025, 12))
            s.line(np.stack([xs, ys], 1), .0022, '#77643f')
            for y in np.arange(.01, ys[-1], .026):
                x0 = np.interp(y, ys, xs)
                side = rng.choice((-1, 1))
                lean, long = side*rng.uniform(.25, .8), rng.uniform(.06, .1)
                reach = .5*(.25-.02)/max(abs(sin(lean)), .01)
                long = min(long, reach)
                way = np.array([sin(lean), cos(lean)])
                tip = np.array([x0, y])+way*long
                tone = rng.choice(['#6d8040', '#7a8a4c', '#5f7238', '#8a945f'])
                s.line([(x0, y), tip], .0011, '#8a9550')
                for t in np.linspace(.12, 1, 13):
                    at = np.array([x0, y])+way*long*t
                    for q in (-1, 1):
                        s.blade(at, lean+q*.75, .021*(1.1-.5*t), .0032, tone, full=.35)
            if k % 2:
                for _ in range(3):
                    y = rng.uniform(.2, .8)
                    c = np.array([np.interp(y, ys, xs), y])
                    for _ in range(16):
                        q = (c+rng.normal(0, 1, 2)*(.006, .014))*s.big
                        r = .0021*s.big
                        s.draw.ellipse([*(q-r), *(q+r)], fill=s.tone(rng.choice(['#b8404f', '#c9606a', '#8f3a3c'])))
    return s.image()


def molle(p):
    """Molle, Schinus molle: a short leaning trunk that forks low, and light curtains of leaves. 6 m."""
    rng = p.rng
    trunk = p.limb((0, 0, -.15), (.42, .12, 1), 1.75, .3, .35, 8)
    lumps = lambda a, m: 1+.10*np.sin(3*a+m*2.2)+.06*np.sin(5*a-m*3)+.55*np.exp(-m/.22)
    p.tube(trunk, np.linspace(.27, .2, len(trunk)), 20, 2, .8, lumps, cap=True)
    hang = []
    for i in range(5):
        a = i*2*pi/5+rng.uniform(-.3, .3)
        big = p.limb(trunk[-1]-UP*.15, (cos(a), sin(a), rng.uniform(1.0, 2.2)), rng.uniform(2.3, 3.0), .5, .5, 8)
        p.tube(big, np.linspace(.15, .065, len(big)), 12, 1, .8, lambda a, m: 1+.08*np.sin(3*a+4*m))
        for j in range(4):
            start = big[round((.5+.5*j/3)*(len(big)-1))]
            b = a+rng.uniform(-1.1, 1.1)
            mid = p.limb(start, (cos(b), sin(b), rng.uniform(.45, 1.6)), rng.uniform(1.1, 1.8), .5, -.1, 6)
            p.tube(mid, np.linspace(.07, .03, len(mid)), 8, 1, .8)
            for k in range(3):
                c = b+rng.uniform(-1.2, 1.2)
                thin = p.limb(mid[round((.45+.27*k)*(len(mid)-1))], (cos(c), sin(c), rng.uniform(.0, .6)), rng.uniform(.6, 1.1), .4, -.8, 4)
                if p.level < 2:
                    p.tube(thin, np.linspace(.026, .01, len(thin)), 5, 1, .8)
                hang += [thin, mid[len(mid)//3:]]
    n, grow = p.few(1150)
    heart = np.array([*trunk[-1][:2], 3.9])
    rng = p.fine
    for _ in range(n):
        path = hang[rng.integers(len(hang))]
        t = rng.uniform(0, len(path)-1)
        i = min(int(t), len(path)-2)
        root = path[i]+(path[i+1]-path[i])*(t-i)+rng.normal(0, .1, 3)
        out = unit((root-heart)*(1, 1, .75)+rng.normal(0, .35, 3))
        flat = unit(out*(1, 1, .0)+rng.normal(0, .55, 3)*(1, 1, .1))
        k = rng.integers(4)
        long = min(rng.uniform(.8, 1.9)*grow**.4, root[2]-1.1)
        depth = np.clip(np.linalg.norm((root-heart)/(2.9, 2.9, 2.5)), .35, 1)
        tint = rng.uniform(.85, 1.1)*(.5+.5*depth)*np.array([1, 1, 1.])
        p.card(root, flat*.55+UP*.25, flat, long, long*.3*grow, (k/4+.004, (k+1)/4-.004, 0, .93), 2.6, unit(out+UP*.35), tint, 4)
    return bark(11, '#3b332c', '#8a7f72', '#a79a88'), molle_sheet()


def palm_sheet():
    """The top half is one side of a green frond, the lower half one of a dry frond. The midrib is at the top of each."""
    s = Leaves(2)
    rng = s.rng
    for row, tones, count in ((0, ['#4c5b2c', '#57682f', '#414f27', '#66733a'], 250), (.5, ['#8d7146', '#a5875a', '#705737', '#98805a'], 170)):
        for t in np.sort(rng.uniform(.0, .985, count)):
            long = .43*(np.clip(t/.16, .12, 1)**.8)*np.clip((1.06-t)/.5, .0, 1)**.55
            lean = rng.normal(.72, .1 if not row else .3)
            long = min(long, .47/max(cos(lean), .3), (1-t)/max(sin(lean), .1))
            s.blade((t, row+.004), lean, long, .0105, rng.choice(tones), bend=rng.normal(-.15, .12), full=.3)
        s.draw.rectangle([0, row*s.big, s.big, (row+.008)*s.big], fill=s.tone('#8f8a4e' if not row else '#8a6a40', .02))
    return s.image()


def palm_wood():
    """Grey old leaf bases in a diamond pattern: eight go round, and a row is 0.125 of the picture."""
    rng = np.random.default_rng(5)
    size = 1024
    y, x = np.mgrid[:size, :size]/size
    row = np.floor(y*8)
    d = np.minimum(*(np.abs(np.mod(x*8+s*y*8+.5, 1)-.5) for s in (1, -1)))*2
    grain, blotch = noise(rng, size, .6, 20, 500, 1, 4), noise(rng, size, 1.3, 2, 80)
    height = np.clip(d*2.2, 0, 1)*.8+.2*grain
    t = np.clip(height*.9+.25*(blotch-.5), 0, 1)[..., None]
    tone = rgb('#3a3027')*(1-t)+rgb('#87796a')*t
    return tone*(.85+.3*grain[..., None])+0*row[..., None], height


def frond(p, root, way, long, droop, dry, shade, width=.62):
    """A midrib with a strip of leaflets on each side, in the shape of a wide V."""
    rng = p.rng
    steps = 12
    way, point, path, ways = unit(way), np.asarray(root, float), [], []
    for i in range(steps+1):
        path.append(point)
        ways.append(way)
        way = unit(way-UP*droop*(.35+1.3*i/steps)/steps)
        point = point+way*long/steps
    path, ways = p.fewer(np.array(path)), p.fewer(np.array(ways))
    steps = len(path)-1
    side = unit(np.cross(ways, UP+ways[0]*.01))
    top = unit(np.cross(side, ways))
    t = np.linspace(0, 1, steps+1)
    v = .5 if dry else 0
    for s in (-1, 1):
        edge = path+(side*s*.86+top*(.42 if not dry else -.2))*width
        edge -= UP*(.10*t)[:, None]
        grid = np.stack([path, edge], 1)
        uv = np.stack([np.stack([t, np.full_like(t, v+.002)], 1), np.stack([t, np.full_like(t, v+.497)], 1)], 1)
        normal = np.repeat(unit(top*.8+side*s*-.25+UP*.3)[:, None], 2, 1)
        if s > 0:
            grid, uv, normal = grid[:, ::-1], uv[:, ::-1], normal[:, ::-1]
        p.skin(grid, uv, 'leaf', normal, np.asarray(shade)*rng.uniform(.9, 1.1)*np.ones(3))
    if p.level < 1:
        p.tube(path[:steps//2+2]-top[:steps//2+2]*.01, np.linspace(.035, .012, steps//2+2), 4, .2, .1, shade=(1.5, 1.45, .9) if not dry else (1.5, 1.2, .8))


def palm(p):
    """Canary palm, Phoenix canariensis, as on the promenades: a thick trunk, a very full crown, and some dry leaves. 11 m."""
    rng = p.rng
    high, rise = 7.6, .25
    z = np.arange(-.15, high+.01, rise/2 if p.level < 1 else (.8 if p.level < 2 else 2.6))
    path = np.stack([.16*np.sin(z/high*1.5), 0*z, z], 1)
    bases = lambda a, m: 1+.10*np.clip(1-2*np.minimum(*(abs(np.mod(a*8/2/pi+s*m/rise+.5, 1)-.5) for s in (1, -1)))*1., 0, 1)*-1+.05
    wide = .36+.16*np.exp(-np.maximum(z, 0)/.35)+.15*np.exp(-((z-high+.1)/.55)**2)
    p.tube(path, wide, 32, 1, .5, bases if p.level < 1 else None)
    top = path[-1]
    n, grow = p.few(92)
    n = max(n, (92, 54, 30)[p.level])
    for i in range(n):
        t = (i+.5)/n  # from the young leaves in the middle to the old ones below
        a = i*2.39996+rng.normal(0, .08)
        rise_ = 1.45-2.0*t**.9
        way = (cos(a)*cos(rise_), sin(a)*cos(rise_), sin(rise_))
        frond(p, top+np.array([cos(a), sin(a), 0])*.3*t**.5+UP*(.25-.45*t), way, rng.uniform(3.9, 4.6)*(.72+.28*min(1, t*3)), 1.15+.5*t, False,
              np.array([1.08, 1.05, .95])*(.72+.34*(1-t)**.5), .6*(1, 1.15, 1.45)[p.level])
    for i in range((22, 12, 7)[p.level]):
        a = i*2.39996+.7
        frond(p, top+np.array([cos(a), sin(a), 0])*.38-UP*rng.uniform(.3, .6), (cos(a), sin(a), -.75), rng.uniform(1.9, 2.8), 1.5, True, .8, .4)
    return palm_wood(), palm_sheet()


def twig_sheet(seed, tones, back, stem, long, wide, pairs):
    """Four twigs with leaves in pairs."""
    s = Leaves(seed)
    rng = s.rng
    for k in range(4):
        x0, y0 = (k % 2)*.5+.25, (k//2)*.5+.005
        for branch in range(7):
            lean = (branch-3)*.24+rng.normal(0, .05)
            start = np.array([x0, y0+abs(rng.normal(0, .03))])
            reach = min(.46/cos(lean), .235/max(abs(sin(lean)), .01))*rng.uniform(.82, .95)
            way = np.array([sin(lean), cos(lean)])
            s.line([start, start+way*(reach-long*.6)], .0022, stem)
            for t in np.linspace(.1, 1, pairs):
                at = start+way*(reach-long)*t
                for q in (-1, 1):
                    s.blade(at, lean+q*rng.uniform(.35, .95), long*rng.uniform(.75, 1.05), wide, rng.choice(tones) if rng.random() < .72 else back, rng.normal(0, .15), .5)
    return s.image()


def olive(p):
    """Olive, Olea europaea, as in a farm grove: a hollow twisted trunk and a dense grey-green crown. 5 m, for rows 7 or 8 m apart."""
    rng = p.rng
    trunk = p.limb((0, 0, -.15), (.1, -.06, 1), 1.45, .25, .3, 10)
    rope = lambda a, m: 1+.17*np.sin(3*a+m*2.6)+.09*np.sin(7*a+m*3.4)+.6*np.exp(-m/.2)
    p.tube(trunk, np.linspace(.23, .2, len(trunk)), 28, 2, .8, rope, cap=True)
    ends = []
    for i in range(4):
        a = i*2*pi/4+rng.uniform(-.3, .3)
        big = p.limb(trunk[-1]-UP*.12, (cos(a), sin(a), rng.uniform(.9, 2.0)), rng.uniform(1.3, 1.9), .5, .2, 6)
        p.tube(big, np.linspace(.13, .055, len(big)), 12, 1, .8, lambda a, m: 1+.1*np.sin(3*a+5*m))
        for j in range(5):
            b = a+rng.uniform(-1.3, 1.3)
            mid = p.limb(big[round((.5+.5*j/4)*(len(big)-1))], (cos(b), sin(b), rng.uniform(.2, 1.3)), rng.uniform(.8, 1.3), .45, 0, 5)
            p.tube(mid, np.linspace(.05, .014, len(mid)), 6, 1, .8)
            ends.append(mid[1:])
    n, grow = p.few(1350)
    heart = np.array([*trunk[-1][:2], 3.05])
    lobes = [e[-1]-(e[-1]-heart)*.2 for e in ends]
    rng = p.fine
    for _ in range(n):
        lobe = lobes[rng.integers(len(lobes))]
        way = p.sphere()
        root = lobe+way*rng.uniform(.3, 1)**.5*(.62, .62, .52)
        out = unit(root-heart+way*.6)
        depth = np.clip(np.linalg.norm((root-heart)/(2.2, 2.2, 1.9)), .3, 1)
        k = rng.integers(4)
        size = rng.uniform(.4, .6)*grow
        face = unit(out+rng.normal(0, .6, 3))
        cell = ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498)
        p.card(root, unit(out*.7+rng.normal(0, .6, 3)), face, size, size, cell, .5, unit(out+UP*.25), rng.uniform(.85, 1.12)*(.38+.66*depth), 1)
    return bark(21, '#2c2520', '#7d7263', '#8f8876', (4, 2)), twig_sheet(3, ['#69754e', '#77835d', '#5b6743', '#838c68'], '#a9b096', '#6d6248', .062, .0125, 9)


def cane_sheet():
    """Three stems with long arching leaves, and a plume. The root is at the top of the sheet."""
    s = Leaves(4)
    rng = s.rng
    for k in range(3):
        x = (k+.5)/4
        s.line([(x, 0), (x, .93)], .004, '#a3a062')
        for i, y in enumerate(np.sort(rng.uniform(.14, .92, 21))):
            side = 1 if i % 2 else -1
            dry = y < .3 or rng.random() < .07
            tone = rng.choice(['#b39d68', '#a38a55'] if dry else ['#7c9148', '#8a9c52', '#6b8040', '#95a35f'])
            s.blade((x, y), side*rng.uniform(.25, .6), rng.uniform(.10, .155), .012, tone, side*rng.uniform(.6, 2.3)*(1.3 if dry else 1), .25, '#b3b77a' if not dry else None)
    x = .875
    for _ in range(900):
        y = rng.uniform(.02, .9)
        wide = .095*sin(pi*np.clip(y/.95, 0, 1)**.6)
        s.blade((x+rng.normal(0, .006), y), rng.choice((-1, 1))*rng.uniform(.15, .5), rng.uniform(.4, 1)*max(wide, .01)*1.2, .003, rng.choice(['#c9b894', '#b8a37c', '#d8cba9', '#a48f69']))
    return s.image()


def cane(p):
    """Carrizo, Arundo donax: the wall of cane along canals and field edges. A clump 2.4 m wide and 5 m high."""
    rng = p.rng
    n, grow = (58, 34, 22)[p.level], (1, 1.2, 1.5)[p.level]
    for i in range(n):
        r, a = 1.05*((i+.5)/n)**.5, i*2.39996
        root = np.array([r*cos(a), r*sin(a)*.8, 0])+np.array([*rng.normal(0, .06, 2), -.05])
        lean = unit([cos(a)*r*.17+rng.normal(0, .09), sin(a)*r*.17+rng.normal(0, .09), 1])
        high = rng.uniform(3.3, 4.9)*(1-.12*r)
        steps = 4 >> p.level or 1
        t = np.linspace(0, 1, steps+1)[:, None]
        path = root+lean*high*t+lean*(1, 1, 0)*high*.55*t**2.2
        young = rng.uniform(.85, 1.1)
        if p.level < 2:
            p.tube(path, np.linspace(.014, .006, steps+1), 4, .3, .5, shade=(young, young, young*.9))
        turn = rng.uniform(0, pi)
        k = rng.integers(3)
        for q in range(2):
            b = turn+q*pi/2
            side = np.array([cos(b), sin(b), 0])
            wide = high*.13*1.05*grow
            # A leaf is as long as the sheet says: a quarter of its width for 93 % of its length.
            grid = np.stack([path-side*wide, path+side*wide], 1)
            uv = np.stack([np.stack([0*t[:, 0]+k/4+.002, t[:, 0]*.99], 1), np.stack([0*t[:, 0]+(k+1)/4-.002, t[:, 0]*.99], 1)], 1)
            face = np.cross(side, UP)
            out = unit(np.array([cos(a), sin(a), 0])*(r+.15)+UP*.35)
            if face@out < 0:
                grid, uv = grid[:, ::-1], uv[:, ::-1]
            tone = (.45+.6*t**.7)*np.array([young, young, young*.95])
            p.skin(grid, uv, 'leaf', out, np.repeat(tone[:, None], 2, 1))
        if i % 3 == 0:
            tip, way = path[-1]-lean*.05, unit(path[-1]-path[-2])
            for q in range(2):
                b = turn+q*pi/2
                p.card(tip, way, (cos(b), sin(b), 0), .62, .17*grow, (.752, .998, 0, .95), .35, unit((cos(a), sin(a), .6)), 1., 2)
    wood, height = bark(31, '#8f8a55', '#b0a768', '#a79a63', (1, 6))
    return (wood, height*.2), cane_sheet()


def maize_sheet():
    """The left half is one leaf with its midrib, which runs down the sheet. The right half is a flower head of many threads."""
    s = Leaves(6, 1024)
    rng = s.rng
    s.draw.rectangle([0, 0, s.big*.49, s.big], fill=s.tone('#6f8a3c', 0))
    for x in np.linspace(0, .49, 60):
        s.line([(x, 0), (x, 1)], .003, rng.choice(['#6a8438', '#7a9444', '#62793a', '#839a50']))
    s.line([(.245, 0), (.245, 1)], .022, '#b3bd80')
    for _ in range(26):
        x = .75+rng.normal(0, .004)
        s.blade((x, rng.uniform(.02, .35)), rng.normal(0, .28), rng.uniform(.4, .62), .016, rng.choice(['#c4ab6a', '#b0955a', '#d2bd83']), full=.6)
    s.line([(.75, 0), (.75, .6)], .012, '#a89a58')
    return s.image()


def maize(p):
    """Three metres of a maize row with a plant every 0.25 m. Put the rows 0.8 m apart. 2.2 m."""
    rng = p.rng
    for i in range(12):
        root = np.array([-1.5+(i+.5)*.25+rng.normal(0, .02), rng.normal(0, .025), 0])
        high, turn = rng.uniform(1.75, 2.0), rng.normal(pi/2, .5)
        young = rng.uniform(.88, 1.1)
        stem = np.array([root-UP*.05, root+UP*high*.5+(*rng.normal(0, .015, 2), 0), root+UP*high+(*rng.normal(0, .03, 2), 0)])
        if p.level < 3:
            p.tube(stem[::2] if p.level == 2 else stem, (.022, .012) if p.level == 2 else (.014, .012, .006), 5, .3, 1, shade=(young*.95, young, young*.8))
        for j in range((11, 7, 6)[p.level]):
            t = (j+.6)/(11, 7, 6)[p.level]
            a = turn+pi*(j % 2)+rng.normal(0, .3)
            long = (.85-.75*(t-.42)**2)*rng.uniform(.85, 1.05)
            way, point = unit((cos(a)*.62, sin(a)*.62, 1)), root+UP*high*(.1+.84*t)
            rows, steps = [], (6, 3, 2)[p.level]
            side = np.array([-sin(a), cos(a), 0])
            wides = []
            way, fold = unit(way), 6//steps
            for k in range(7):
                f = k/6
                w = .047*(1.03-f**2.6)*(.65+.35*min(1, f*5))*(1, 1.15, 1.6)[p.level]
                up = unit(np.cross(way, side))*(-1 if np.cross(way, side)[2] < 0 else 1)
                if k % fold == 0:
                    rows.append([point-side*w+up*w*.45, point, point+side*w+up*w*.45] if p.level < 1 else [point-side*w, point+side*w])
                    wides.append(f)
                point, way = point+way*long/6, unit(way-UP*2.5*(.35+f)/6)
            us = (.002, .245, .488) if p.level < 1 else (.002, .488)
            dry = t < .2
            tone = np.array([1.5, 1.15, .95]) if dry else np.array([1, 1, 1])*(.72+.4*t)
            p.skin(np.array(rows)[:, ::-1], [[(u, f*.98+.01) for u in us[::-1]] for f in wides], 'leaf', None, tone*young)
        for q in range(2 if p.level < 2 else 1):
            p.card(stem[-1]-UP*.04, UP, (cos(q*pi/2+turn), sin(q*pi/2+turn), 0), .34, .3, (.51, .99, 0, .98), 0, unit((cos(turn), sin(turn), .7)), 1, 1)
        if p.level < 1:
            a = turn+rng.choice((0, pi))+.4
            at = root+UP*high*.48
            p.tube([at, at+np.array([cos(a)*.05, sin(a)*.05, .07]), at+np.array([cos(a)*.08, sin(a)*.08, .16]), at+np.array([cos(a)*.095, sin(a)*.095, .23])], (.012, .026, .024, .005), 6, .5, 1, shade=(1.0, 1.1, .75))
    wood, height = bark(41, '#6f7f3c', '#94a050', '#a5a55e', (1, 8))
    return (wood, height*.2), maize_sheet()


def cactus_sheet():
    """The left half is a spray of spines, the right half clear."""
    s = Leaves(8, 512)
    for _ in range(46):
        s.blade((.24+s.rng.normal(0, .02), .03+abs(s.rng.normal(0, .04))), s.rng.normal(0, .42), s.rng.uniform(.4, .9), .012, s.rng.choice(['#4a3d33', '#77695a', '#2d2621', '#9a8c78']), full=.2)
    return s.image()


def cactus(p):
    """Candelabro, Browningia candelaris: one spiny trunk, then a loose crown of smooth arms that bend. 4.4 m."""
    rng = p.rng
    trunk = p.limb((0, 0, -.1), (.05, .03, 1), 2.3, .09, .15, 12)
    ribs = lambda n, deep: lambda a, m: 1+deep*np.cos(n*a)
    p.tube(trunk, np.linspace(.2, .165, len(trunk)), 36, 1, .5, ribs(12, .07) if p.level < 2 else None, v=(0, .5), shade=.85, cap=True)
    n, grow = p.few(620)
    rng = p.fine
    for i in range(n):
        t, a = rng.uniform(.03, .97), rng.integers(24)*2*pi/24
        k = t*(len(trunk)-1)
        j = min(int(k), len(trunk)-2)
        at = trunk[j]+(trunk[j+1]-trunk[j])*(k-j)
        out = np.array([cos(a), sin(a), rng.normal(0, .35)])
        size = rng.uniform(.09, .15)*grow
        p.card(at+out*(1, 1, 0)*.175, out, (-sin(a)+rng.normal(0, .5), cos(a), rng.normal(0, .8)), size, size*.8, (0, .5, 0, 1), 0, unit(out+UP*.3), rng.uniform(.8, 1.2), 1)
    rng = p.rng
    roots = []
    for i in range(44):
        a = i*2.39996+rng.normal(0, .35)
        t = (i % 22+.5)/22
        rise = 1.35-1.25*t+rng.normal(0, .15)
        # The second half grows out of the first arms.
        root = trunk[-1]-UP*(-.08+.5*t**1.3)+np.array([cos(a), sin(a), 0])*.07 if i < 22 else roots[i-22]
        long = rng.uniform(.9, 1.9) if i < 22 else rng.uniform(.5, 1.1)
        steps = 12
        way, point, path = unit((cos(a)*cos(rise), sin(a)*cos(rise), sin(rise))), root, [root]
        sag, turn = rng.uniform(-.6, 2.3), rng.normal(0, .9)
        for k in range(steps):
            f = k/steps
            way = unit(way+UP*(.9-2.0*f*max(sag, 0)/1.3)/steps*1.5+np.array([-sin(a), cos(a), 0])*turn/steps)
            point = point+way*long/steps
            path.append(point)
        roots.append(path[4])
        path = p.fewer(np.array(path))
        size = np.full(len(path), rng.uniform(.03, .041))
        size[0], size[-1] = .03, .014
        if p.level < 1:
            size[-2] *= .85
        dead = rng.random() < .12
        tint = rng.uniform(.85, 1.1)
        if p.level == 2 and i >= 22:
            continue
        tone = np.array([.5, .42, .36]) if dead else np.array([1, 1, 1])*tint
        p.tube(path, size*(1, 1.05, 1.15)[p.level], 16, 1, .8, ribs(8, .1) if p.level < 1 else None, v=(.5, 1), shade=tone)
    # The left half of the wood is the corky trunk, the right half the smooth skin of the arms.
    cork, h1 = bark(51, '#2a231d', '#6b5d4f', '#857765', (2, 5), 512)
    rng = np.random.default_rng(52)
    blotch, grain = noise(rng, 512, 1.3, 1, 60), noise(rng, 512, .5, 30, 250, 1, 2)
    tone = rgb('#6c6d48')*(1-blotch[..., None])+rgb('#79604a')*blotch[..., None]
    skin = tone*(.85+.3*grain[..., None])
    colour, height = np.concatenate([cork, skin], 1), np.concatenate([h1, .25*grain], 1)
    return (np.repeat(colour, 2, 0), np.repeat(height, 2, 0)), cactus_sheet()


PLANTS = {'molle-tree': (molle, 7), 'canary-palm': (palm, 3), 'olive-tree': (olive, 5), 'carrizo-cane': (cane, 4),
          'maize-row': (maize, 6), 'candelabro-cactus': (cactus, 9)}


def save(path, name, p, wood, leaf):
    """Write a binary glTF file. Leaves are seen from both sides."""
    blob, views, accessors, prims = bytearray(), [], [], []

    def view(data, **more):
        blob.extend(b'\0'*(-len(blob) % 4))
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data), **more))
        blob.extend(data)
        return len(views)-1

    def accessor(a, kind, code, **more):
        target = 34963 if kind == 'SCALAR' else 34962
        accessors.append(dict(bufferView=view(a.tobytes(), target=target), componentType=code, count=len(a), type=kind, **more))
        return len(accessors)-1

    def picture(image, form):
        out = io.BytesIO()
        image.save(out, form, **(dict(quality=90) if form == 'JPEG' else dict(optimize=True)))
        return dict(bufferView=view(out.getvalue()), mimeType='image/'+form.lower())
    count = 0
    for m, kind in enumerate(('wood', 'leaf')):
        if not p.parts[kind]:
            continue
        first, sets, faces = 0, [], []
        for part in p.parts[kind]:
            sets.append(part[:4])
            faces.append(part[4]+first)
            first += len(part[0])
        at, normal, uv, shade = (np.concatenate(c) for c in zip(*sets))
        faces = np.concatenate(faces)
        used = np.unique(faces)
        new = np.zeros(len(at), int)
        new[used] = np.arange(len(used))
        at, normal, uv, shade, faces = at[used], normal[used], uv[used], shade[used], new[faces]
        turn = lambda v: np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1).astype('<f4')
        # A colour over 1 is not allowed, so the picture is a bit brighter instead.
        shade = np.c_[np.clip(shade/1.25, 0, 1), np.ones(len(shade))]
        at = turn(at)
        prims.append(dict(attributes=dict(
            POSITION=accessor(at, 'VEC3', 5126, min=at.min(0).tolist(), max=at.max(0).tolist()),
            NORMAL=accessor(turn(unit(normal)), 'VEC3', 5126), TEXCOORD_0=accessor(uv.astype('<f4'), 'VEC2', 5126),
            COLOR_0=accessor(np.uint16(shade*65535), 'VEC4', 5123, normalized=True)),
            indices=accessor(faces.ravel().astype('<u4'), 'SCALAR', 5125), material=m))
        count += len(faces)
    colour, height = wood
    small = lambda im: im.resize([s >> p.level for s in im.size], Image.LANCZOS) if p.level else im
    bright = np.array(leaf).astype(float)
    bright[..., :3] = np.clip(bright[..., :3]*1.11, 0, 255)  # 1.25 in light is about 1.11 in the numbers of the picture
    images = [picture(small(Image.fromarray(np.uint8(np.clip(colour*1.11, 0, 255)))), 'JPEG'), picture(small(relief(height, 5)), 'JPEG'),
              picture(small(Image.fromarray(np.uint8(bright))), 'PNG')]
    wood_look = dict(name='wood', normalTexture=dict(index=1), pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicFactor=0, roughnessFactor=.92))
    leaf_look = dict(name='leaf', alphaMode='MASK', alphaCutoff=.4, doubleSided=True,
                     pbrMetallicRoughness=dict(baseColorTexture=dict(index=2), metallicFactor=0, roughnessFactor=.72))
    doc = dict(asset=dict(version='2.0', generator='scene-cli plant kit'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name=name)],
               meshes=[dict(name=name, primitives=prims)], materials=[wood_look, leaf_look], samplers=[dict(magFilter=9729, minFilter=9987)],
               textures=[dict(source=i, sampler=0) for i in range(3)], images=images, accessors=accessors, bufferViews=views)
    blob.extend(b'\0'*(-len(blob) % 4))
    doc['buffers'] = [dict(byteLength=len(blob))]
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    path.write_bytes(struct.pack('<4sIIII', b'glTF', 2, 28+len(text)+len(blob), len(text), 0x4e4f534a)+text+struct.pack('<II', len(blob), 0x4e4942)+blob)
    everything = np.concatenate([q[0] for k in p.parts.values() for q in k])
    return count, everything.max(0)-everything.min(0)


def main():
    out, names = Path(sys.argv[1]), sys.argv[2:] or list(PLANTS)
    out.mkdir(parents=True, exist_ok=True)
    for name in names:
        make, seed = PLANTS[name]
        looks = None
        for level in range(LEVELS):
            p = Plant(seed, level)
            looks = make(p)
            file = out/f"{name}{f'-lod{level}' if level else ''}.glb"
            count, size = save(file, name, p, *looks)
            print(f'{file.name:28}{count:7} triangles  {size[0]:.1f} x {size[1]:.1f} x {size[2]:.1f} m  {file.stat().st_size/1e6:.1f} MB', flush=True)


if __name__ == '__main__':
    main()
