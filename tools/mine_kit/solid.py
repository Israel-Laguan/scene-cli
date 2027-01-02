"""What the mining kit is made with: bars, plates, sheets of ground, materials that repeat, and the file format.

Large pieces cannot have one picture each, so every material is a tile that repeats in metres.
"""
import io
import json
from math import cos, pi, sin
from pathlib import Path
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage
from scipy.spatial import cKDTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'plant_kit'))
from grow import noise, relief, rgb, unit  # noqa: E402

FONT = '/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'
DUST = rgb('#b9a88f')


class Build:
    """Triangles by material. z is up, and the front of a piece looks to -y."""
    def __init__(self, seed=1):
        self.rng, self.parts, self.move = np.random.default_rng(seed), {}, np.eye(4)

    def at(self, x=0, y=0, z=0, turn=0., tip=0., roll=0., size=(1, 1, 1)):
        """Place what follows: first `roll` about y, then `tip` about x, then `turn` about z."""
        c, s, e, f, g, h = cos(turn), sin(turn), cos(tip), sin(tip), cos(roll), sin(roll)
        m = np.eye(4)
        m[:3, :3] = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])@np.array([[1, 0, 0], [0, e, -f], [0, f, e]])@np.array([[g, 0, h], [0, 1, 0], [-h, 0, g]])@np.diag(size)
        m[:3, 3] = x, y, z
        self.move = m
        return self

    def add(self, tris, kind, normals=None, shade=1., uv=None):
        tris = np.asarray(tris, float)
        flat = np.cross(tris[:, 1]-tris[:, 0], tris[:, 2]-tris[:, 0])
        good = np.linalg.norm(flat, axis=1) > 1e-10
        normals = np.repeat(flat[:, None], 3, 1) if normals is None else np.broadcast_to(normals, tris.shape)
        shade = np.broadcast_to(np.asarray(shade, float).reshape((-1, 1, 1) if np.ndim(shade) == 1 else np.shape(shade)+(1,)*(3-np.ndim(shade))), tris.shape)
        r = self.move[:3, :3]
        flip = np.linalg.det(r) < 0
        p, n = tris@r.T+self.move[:3, 3], unit(normals@np.linalg.inv(r))
        if flip:
            p, n, shade = p[:, ::-1], n[:, ::-1], shade[:, ::-1]
        self.parts.setdefault(kind, []).append((p[good], n[good], shade[good], None if uv is None else np.asarray(uv, float)[good]))

    def quads(self, q, kind, **more):
        q = np.asarray(q, float).reshape(-1, 4, 3)
        self.add(np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]), kind, **more)

    def box(self, x, y, z, kind, shade=1.):
        p = np.array([(a, b, c) for c in z for b in y for a in x])
        self.quads(p[[(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]], kind, shade=shade)

    def beam(self, a, b, w, kind, h=None, shade=1.):
        """A square bar between two points."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        way = unit(b-a)
        side = unit(np.cross(way, (0, 0, 1) if abs(way[2]) < .95 else (0, 1, 0)))*w/2
        up = unit(np.cross(side, way))*(h or w)/2
        ring = [-side-up, side-up, side+up, -side+up]
        for i in range(4):
            u, v = ring[i], ring[(i+1) % 4]
            self.quads([a+u, a+v, b+v, b+u], kind, shade=shade)
        self.quads([a+ring[3], a+ring[2], a+ring[1], a+ring[0]], kind, shade=shade)
        self.quads([b+r for r in ring], kind, shade=shade)

    def rod(self, a, b, r, kind, sides=8, shade=1., ends=True):
        self.pipe([a, b], r, kind, sides, shade, ends)

    def pipe(self, path, r, kind, sides=12, shade=1., ends=True):
        path = np.asarray(path, float)
        r = np.broadcast_to(r, len(path))
        way = unit(np.gradient(path, axis=0))
        side = unit(np.cross(way[0], (0, 0, 1) if abs(way[0][2]) < .9 else (1, 0, 0)))
        t, rings, outs = np.linspace(0, 2*pi, sides+1), [], []
        for p, w, q in zip(path, way, r):
            side = unit(side-w*(side@w))
            out = np.cos(t)[:, None]*side+np.sin(t)[:, None]*np.cross(w, side)
            rings.append(p+out*q)
            outs.append(out)
        self.sheet(rings, kind, normals=outs, shade=shade)
        if ends:
            for p, ring, w in ((path[0], rings[0][::-1], -way[0]), (path[-1], rings[-1], way[-1])):
                self.add([(p, a, b) for a, b in zip(ring, ring[1:])], kind, normals=w, shade=shade)

    def sheet(self, grid, kind, normals=None, shade=1., uv=None, smooth=True):
        """A skin through rows of points. Its front is where the columns run to the right when the rows run up."""
        g = np.asarray(grid, float)
        rows, cols = g.shape[:2]
        if normals is None:
            normals = unit(np.cross(np.gradient(g, axis=1), np.gradient(g, axis=0)))
        normals = np.asarray(normals, float)
        i = np.arange(rows*cols).reshape(rows, cols)
        a, b, c, d = (q.ravel() for q in (i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]))
        f = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
        s = np.broadcast_to(np.asarray(shade, float).reshape(np.shape(shade)+(1,)*(3-np.ndim(shade))), g.shape).reshape(-1, 3)
        self.add(g.reshape(-1, 3)[f], kind, normals=normals.reshape(-1, 3)[f] if smooth else None, shade=s[f], uv=None if uv is None else np.asarray(uv, float).reshape(-1, 2)[f])

    def lathe(self, outline, kind, sides=24, shade=1.):
        """Turn (radius, height) pairs, from the bottom up, round the z axis. Each step has its own flat light."""
        t = np.linspace(0, 2*pi, sides+1)
        for (r, z), (q, w) in zip(outline, outline[1:]):
            n = unit(np.array([w-z, r-q]))
            rows = [np.stack([a*np.cos(t), a*np.sin(t), np.full_like(t, h)], 1) for a, h in ((r, z), (q, w))]
            normal = np.stack([n[0]*np.cos(t), n[0]*np.sin(t), np.full_like(t, n[1])], 1)
            self.sheet(rows, kind, normals=[normal, normal], shade=shade)

    def board(self, text, a, b, c, kind='sign'):
        """A picture on a rectangle: lower left corner, lower right corner, upper left corner. The front only."""
        a, b, c = (np.asarray(q, float) for q in (a, b, c))
        d = b+c-a
        self.signs = getattr(self, 'signs', [])
        n = len(self.signs)
        self.signs.append((text, np.linalg.norm(b-a), np.linalg.norm(c-a)))
        self.add([(a, b, d), (a, d, c)], kind, uv=[((0, n+1), (1, n+1), (1, n)), ((0, n+1), (1, n), (0, n))])

    def rocks(self, spots, kind, flat=.75):
        """Sharp loose blocks: (x, y, z, size)."""
        for x, y, z, s in spots:
            p = unit(self.rng.normal(size=(9, 3)))*s/2*self.rng.uniform(.75, 1.15, (9, 1))*(1, 1, flat)
            from scipy.spatial import ConvexHull
            hull = ConvexHull(p)
            t = p[hull.simplices]
            out = (np.cross(t[:, 1]-t[:, 0], t[:, 2]-t[:, 0])*t.mean(1)).sum(1) < 0
            t[out] = t[out][:, ::-1]
            self.add(t+np.array([x, y, z+s*.2]), kind, shade=self.rng.uniform(.8, 1.1))


# Materials: a function for the picture, its size in metres, roughness and metal.

def tint(colour, x):
    return colour*np.asarray(x)[..., None]


def blend(a, b, t):
    t = np.asarray(t)[..., None]
    return a*(1-t)+b*t


def step(x, a, b):
    t = np.clip((x-a)/(b-a), 0, 1)
    return t*t*(3-2*t)


def cells(rng, n, size=1024):
    """The nearest of n points for each texel, with the edges joined: (which, distance, distance to the next, offset)."""
    p = rng.uniform(0, 1, (n, 2))
    far = np.concatenate([p+(a, b) for a in (-1, 0, 1) for b in (-1, 0, 1)])
    y, x = np.mgrid[:size, :size]/size
    q = np.stack([x, y], -1)
    d, i = cKDTree(far).query(q, k=2)
    return i[..., 0] % n, d[..., 0], d[..., 1], q-far[i[..., 0]]


def broken(seed, low, high, sizes=((60, 1.), (420, .45), (3000, .2)), dust=.35):
    """Blasted rock: facets with sharp edges, in three sizes."""
    def make():
        rng = np.random.default_rng(seed)
        height, tone = 0, 0
        for n, k in sizes:
            which, d, e, off = cells(rng, n)
            lean = rng.normal(0, 1, (n, 2))[which]
            height = height+k*((off*lean).sum(-1)*n**.5*.55+rng.uniform(0, .5, n)[which]-.35*(1-step(e-d, 0, .16/n**.5)))
            tone = tone+k*rng.uniform(0, 1, n)[which]
        height = (height-height.min())/np.ptp(height)
        tone = step(tone, tone.min(), tone.max())*.6+.4*noise(rng, 1024, 1.2, 2, 200)
        colour = blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), tone)
        colour = tint(colour, .68+.5*step(height, .2, .8))
        return blend(colour, DUST, dust*step(height, .35, .8)*noise(rng, 1024, 1.3, 1, 30)), height*1.3
    return make


def gravel(seed, low, high, n=9000):
    """Dusty ground with small stones."""
    def make():
        rng = np.random.default_rng(seed)
        which, d, e, _ = cells(rng, n)
        stone = (rng.uniform(0, 1, n) < .35)[which]*step(.5/n**.5-d, 0, .35/n**.5)
        cloud, grain = noise(rng, 1024, 1.3, 1, 60), noise(rng, 1024, .4, 60, 500)
        colour = blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .7*cloud+.3*grain)
        return blend(colour, tint(rgb(high)*1.05, rng.uniform(.6, 1.1, n)[which]), stone*.8), .5*stone+.12*grain
    return make


def painted(seed, colour, wear=.9, dust=.3, rust='#5a3526'):
    """Paint on steel: faded, chipped down to old rust, and dusty."""
    def make():
        rng = np.random.default_rng(seed)
        chip, cloud, grain = noise(rng, 1024, 1.25, 4, 300), noise(rng, 1024, 1.5, 1, 14), noise(rng, 1024, .4, 60, 500)
        streak = noise(rng, 1024, 1., 6, 300, 1, 12)
        out = tint(np.broadcast_to(rgb(colour), (1024, 1024, 3)), .86+.16*cloud+.06*streak)
        bare = step(chip+.08*(cloud-.5), wear, wear+.02)
        out = blend(out, rgb('#8b8a84'), step(chip, wear-.02, wear)*.5)
        out = blend(out, tint(rgb(rust), .7+.6*grain), bare)
        out = blend(out, rgb(rust), .35*step(streak, .8, .97))
        return blend(out, DUST*(.92+.12*grain[..., None]), np.clip(dust*(.45+.9*noise(rng, 1024, 1.3, 1, 40)), 0, .95)), .1*grain-.25*bare+.25
    return make


def corrugated(seed, low, high, waves=16, hold=.3):
    """Sheets with waves that run down, in lengths that overlap. `hold` is how much of the zinc is left."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        wave = .5+.5*np.cos(2*pi*waves*x)
        cloud, grain, streak = noise(rng, 1024, 1.5, 1, 30), noise(rng, 1024, .5, 30, 500), noise(rng, 1024, 1., 5, 200, 1, 14)
        sheet = rng.uniform(0, 1, 4)[np.floor(x*4).astype(int)]
        colour = blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .5*cloud+.3*streak+.2*sheet)
        zinc = 1-step(cloud+.3*(streak-.5)+.25*(sheet-.5), hold-.08, hold+.08)
        colour = blend(colour, tint(rgb('#9a9c98'), .85+.25*streak), zinc)
        lap = (np.mod(y*2, 1) < .012)*1.
        colour = tint(colour, (.72+.34*wave)*(1-.45*lap)*(.9+.2*grain))
        return blend(colour, DUST, .28*(1-wave)), .9*wave+.05*grain-.3*lap
    return make


def concrete(seed, low='#8f897e', high='#b3ab9c'):
    def make():
        rng = np.random.default_rng(seed)
        cloud, grain, streak = noise(rng, 1024, 1.5, 1, 50), noise(rng, 1024, .4, 40, 500), noise(rng, 1024, 1., 5, 200, 1, 12)
        crack = 1-step(abs(noise(rng, 1024, 1.7, 2, 120)-.5), .001, .006)
        colour = blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .7*cloud+.3*grain)
        return tint(colour, (1-.3*step(streak, .6, 1))*(1-.35*crack)), .25*grain-.3*crack+.3
    return make


def masonry(seed, low='#776f66', high='#a99f91'):
    """Dressed stone in rows of 0.35 m."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        row = np.floor(y*8).astype(int)
        u = np.mod(x*4+(row % 2)*.5+rng.uniform(-.12, .12, 8)[row], 4)
        col = np.floor(u).astype(int)
        bend = .02*(noise(rng, 1024, 1.4, 4, 60)-.5)
        edge = np.minimum(np.minimum(np.mod(u, 1), 1-np.mod(u, 1))/4, np.minimum(np.mod(y*8, 1), 1-np.mod(y*8, 1))/8)+bend
        stone, grain = step(edge, .003, .012), noise(rng, 1024, .7, 10, 500)
        tone = rng.uniform(0, 1, (8, 4))[row, col]
        colour = tint(blend(np.broadcast_to(rgb(low), (1024, 1024, 3)), rgb(high), .6*tone+.4*noise(rng, 1024, 1.3, 2, 60)), .85+.25*grain)
        green = step(noise(rng, 1024, 1.4, 1, 30, 1, 4), .82, .95)*.5
        return blend(blend(rgb('#4f473f')*np.ones_like(colour), colour, stone), rgb('#6f9a86'), green*stone), .8*stone+.2*grain
    return make


def panels(seed):
    """Light steel panels of a dome, 2 x 2 to a tile, with seams and rain marks in the dust."""
    def make():
        rng = np.random.default_rng(seed)
        y, x = np.mgrid[:1024, :1024]/1024
        seam = np.minimum(*(np.minimum(np.mod(c*2, 1), 1-np.mod(c*2, 1)) for c in (x, y)))
        line = 1-step(seam, .008, .02)
        tone = rng.uniform(.93, 1.05, (2, 2))[np.floor(y*2).astype(int), np.floor(x*2).astype(int)]
        streak, cloud = noise(rng, 1024, 1., 4, 200, 1, 10), noise(rng, 1024, 1.5, 1, 30)
        colour = tint(blend(np.broadcast_to(rgb('#a79c90'), (1024, 1024, 3)), rgb('#c4b8a8'), .5*cloud+.5*streak), tone*(1-.3*line))
        return blend(colour, rgb('#7c5f4c'), .35*step(streak, .88, .99)), .5-.45*line+.04*cloud
    return make


def plain(seed, colour, spread=.2, grainy=.1):
    def make():
        rng = np.random.default_rng(seed)
        cloud, grain = noise(rng, 512, 1.3, 1, 40), noise(rng, 512, .4, 30, 250)
        return tint(np.broadcast_to(rgb(colour), (512, 512, 3)), 1-spread/2+spread*(.6*cloud+.4*grain)), grainy*grain
    return make


def crust(seed):
    """What dried out of the spill of 2052: yellow and green salts over stained gravel."""
    def make():
        rng = np.random.default_rng(seed)
        which, d, e, _ = cells(rng, 2600)
        cloud, grain, fine = noise(rng, 1024, 1.4, 1, 40), noise(rng, 1024, .5, 30, 500), noise(rng, 1024, 1.1, 3, 200)
        edge = 1-(1-step(e-d, 0, .006))*step(fine, .3, .7)
        colour = blend(np.broadcast_to(rgb('#b39d45'), (1024, 1024, 3)), rgb('#a39a52'), step(cloud, .4, .8))
        colour = blend(colour, rgb('#8d7a60'), .8*step(noise(rng, 1024, 1.4, 1, 60), .55, .75))
        colour = blend(colour, rgb('#e0d9be'), .85*step(.35*grain+.65*fine, .48, .66))
        return tint(colour, (.8+.22*edge)*(.88+.24*grain)), .3*edge+.3*grain+.3*fine
    return make


MATERIALS = dict(
    rock=(broken(1, '#6f6660', '#b0a294'), 7, .95, 0), ore=(broken(2, '#8d8176', '#c9bca8', ((500, 1.), (3000, .5)), .2), 3, .95, 0),
    rubble=(broken(3, '#766a5f', '#b5a592', ((240, 1.), (1800, .5)), .45), 5, .96, 0), slope=(broken(4, '#7a5f4a', '#a98767', ((200, 1.), (2000, .6)), .5), 6, .97, 0),
    dirt=(gravel(5, '#8c7f72', '#bdae9b'), 5, .97, 0), mud=(gravel(6, '#7d6a55', '#a8937a', 4000), 3, .97, 0),
    yellow=(painted(11, '#c9982c', .9, .42), 3, .6, 0), yellow_dust=(painted(12, '#c9982c', .93, .8), 3, .85, 0),
    bare=(painted(13, '#8a8580', .8, .45, '#6e5a4c'), 3, .55, .35), steel=(painted(14, '#6d6c68', .86, .3), 2.5, .6, .2), steel_dust=(painted(15, '#6d6c68', .9, .8), 2.5, .85, 0),
    blue=(painted(16, '#3d6682', .88, .3), 3, .65, 0), blue_dust=(painted(17, '#3d6682', .92, .8), 3, .85, 0),
    oxide=(painted(18, '#7d4434', .84, .2), 2.5, .7, 0), oxide_dust=(painted(19, '#7d4434', .9, .65), 2.5, .85, 0),
    iron=(painted(20, '#4b3129', .8, .22, '#6b3d2a'), 2, .85, .1), zinc=(corrugated(21, '#6b4636', '#8a5f49', 16, .8), 1.22, .7, .1),
    rust_sheet=(corrugated(22, '#5f3a2c', '#8f6350', 16, .12), 1.22, .9, 0), tyre=(plain(23, '#6c675f', .35, .3), 1.5, .95, 0),
    belt=(plain(24, '#33302d', .2), 1, .9, 0), glass=(plain(25, '#1f2a2c', .3, .02), 2, .2, 0), wood=(painted(26, '#8b8070', .9, .3, '#5d5347'), 1.5, .95, 0),
    concrete=(concrete(27), 4, .93, 0), masonry=(masonry(28), 2.8, .95, 0), panel=(panels(29), 1, .7, .1), crust=(crust(30), 4, .9, 0),
    green_lamp=(plain(31, '#58d27a', 0), 1, .4, 0), lamp=(plain(32, '#f2e8cf', 0), 1, .3, 0), red=(painted(33, '#9c2f2a', .92, .3), 2, .7, 0), dark=(plain(34, '#1c1917', .3), 2, .98, 0))
GLOW = {'green_lamp': (.25, .9, .4), 'lamp': (.25, .23, .18)}


def sign_sheet(signs):
    """One picture with a row for each board: (text, width, height) where the text is ground|ink|line|line..."""
    wide, high = 1024, 256
    sheet = Image.new('RGB', (wide, high*len(signs)))
    rng = np.random.default_rng(40)
    for i, (text, w, h) in enumerate(signs):
        ground, ink, *lines = text.split('|')
        im = Image.new('RGB', (wide, max(64, round(wide*h/w))), ground)
        d = ImageDraw.Draw(im)
        for k, line in enumerate(lines):
            room = im.height/len(lines)
            size = int(room*.72)
            while size > 8 and d.textlength(line, ImageFont.truetype(FONT, size)) > wide*.9:
                size -= 2
            d.text((wide/2, room*(k+.5)), line, fill=ink, font=ImageFont.truetype(FONT, size), anchor='mm')
        sheet.paste(im.resize((wide, high), Image.LANCZOS), (0, i*high))
    a = np.array(sheet, float)
    wear = np.stack([np.tile(noise(rng, 1024, 1.25, 4, 200), (len(signs)//4+1, 1))[:a.shape[0]]]*3, -1)
    return Image.fromarray(np.uint8(np.where(wear > .93, rgb('#6e4a38'), a*(1-.3*wear)+DUST*.3*wear)))


def save(path, name, b, dusty=('yellow', 'steel', 'blue', 'oxide')):
    """Write a binary glTF file, with y up. Flat tops of painted parts take the dusty version of their paint."""
    groups = {}
    for kind, parts in b.parts.items():
        for p, n, s, uv in parts:
            if kind != 'sign' and uv is None:
                side = abs(n.mean(1)).argmax(1)
                pick = np.array([(1, 2), (0, 2), (0, 1)])[side]
                uv = np.take_along_axis(p, np.repeat(pick[:, None], 3, 1), 2)*(1, -1)/MATERIALS[kind][1]
            top = n.mean(1)[:, 2] > .7
            for mask, k in ((top, kind+'_dust'), (~top, kind)) if kind in dusty else ((np.ones(len(p), bool), kind),):
                if mask.any():
                    groups.setdefault(k, []).append((p[mask], n[mask], s[mask], uv[mask]))
    blob, views, accessors, prims, images, textures, looks = bytearray(), [], [], [], [], [], []

    def view(data, **more):
        blob.extend(b'\0'*(-len(blob) % 4))
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data), **more))
        blob.extend(data)
        return len(views)-1

    def accessor(a, kind, code, **more):
        accessors.append(dict(bufferView=view(a.tobytes(), target=34963 if kind == 'SCALAR' else 34962), componentType=code, count=len(a), type=kind, **more))
        return len(accessors)-1

    def texture(image):
        out = io.BytesIO()
        image.save(out, 'JPEG', quality=88)
        images.append(dict(bufferView=view(out.getvalue()), mimeType='image/jpeg'))
        textures.append(dict(source=len(images)-1, sampler=0))
        return dict(index=len(images)-1)
    turn = lambda v: np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1).astype('<f4')
    count, low, high = 0, [], []
    for m, (kind, parts) in enumerate(sorted(groups.items())):
        p, n, s, uv = (np.concatenate(q).reshape(-1, w) for q, w in zip(zip(*parts), (3, 3, 3, 2)))
        if kind == 'sign':
            uv = uv/(1, len(b.signs))
        rows = np.concatenate([np.round(p, 4), np.round(n, 2), np.round(s, 2), np.round(uv, 4)], 1)
        _, first, index = np.unique(rows, axis=0, return_index=True, return_inverse=True)
        p, n, s, uv = p[first], unit(n[first]), np.clip(s[first]/1.25, 0, 1), uv[first]
        at = turn(p)
        low.append(at.min(0))
        high.append(at.max(0))
        prims.append(dict(material=m, indices=accessor(index.ravel().astype('<u4'), 'SCALAR', 5125), attributes=dict(
            POSITION=accessor(at, 'VEC3', 5126, min=at.min(0).tolist(), max=at.max(0).tolist()), NORMAL=accessor(turn(n), 'VEC3', 5126),
            TEXCOORD_0=accessor(uv.astype('<f4'), 'VEC2', 5126), COLOR_0=accessor(np.uint16(np.c_[s, np.ones(len(s))]*65535), 'VEC4', 5123, normalized=True))))
        count += len(index.ravel())//3
        if kind == 'sign':
            looks.append(dict(name=kind, pbrMetallicRoughness=dict(baseColorTexture=texture(sign_sheet(b.signs)), metallicFactor=0, roughnessFactor=.7)))
            continue
        make, _, rough, metal = MATERIALS[kind]
        colour, height = make()
        look = dict(name=kind, normalTexture=texture(relief(height, 6)), pbrMetallicRoughness=dict(
            baseColorTexture=texture(Image.fromarray(np.uint8(np.clip(colour*1.11, 0, 255)))), metallicFactor=metal, roughnessFactor=rough))
        if kind in GLOW:
            look['emissiveFactor'] = GLOW[kind]
        looks.append(look)
    doc = dict(asset=dict(version='2.0', generator='scene-cli mine kit'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name=name)], meshes=[dict(name=name, primitives=prims)],
               materials=looks, samplers=[dict(magFilter=9729, minFilter=9987)], textures=textures, images=images, accessors=accessors, bufferViews=views)
    blob.extend(b'\0'*(-len(blob) % 4))
    doc['buffers'] = [dict(byteLength=len(blob))]
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    path.write_bytes(struct.pack('<4sIIII', b'glTF', 2, 28+len(text)+len(blob), len(text), 0x4e4f534a)+text+struct.pack('<II', len(blob), 0x4e4942)+blob)
    size = np.max(high, 0)-np.min(low, 0)
    return count, (size[0], size[2], size[1])
