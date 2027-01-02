"""What the plants are made with: limbs, twigs, pictures drawn from numbers, and the file format."""
import io
import json
from math import cos, pi, sin
import struct

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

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
            normals = np.cross(across, np.gradient(grid, axis=0))
            normals = unit(np.where(np.linalg.norm(normals, axis=-1, keepdims=True) < 1e-7, UP, normals))  # the top of a dome is one point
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
            grid, uv, seen = grid[:, ::-1], [r[::-1] for r in uv], -seen
        # Light from the whole crown, and some from the leaf itself, or its back would be black.
        normal = unit(normal)*.5+unit(seen)*.5
        self.skin(grid, uv, 'leaf', normals=unit(normal), shade=shade)

    def few(self, n):
        """How many leaves are left at this level, and how much larger they are."""
        return max(1, round(n*(1, .42, .15)[self.level])), (1, 1.4, 2.1)[self.level]

    def fork(self, base, count, rise, long, thick, turn, many, rise2, long2, thick2, wander=.5, lift=.2, sides=12, half=.5):
        """Limbs out of one point and thinner ones out of those. Gives back the thin ones."""
        rng, ends = self.rng, []
        for i in range(count):
            a = i*2*pi/count+rng.uniform(-.3, .3)
            big = self.limb(base, (cos(a), sin(a), rng.uniform(*rise)), rng.uniform(*long), wander, lift, 6)
            self.tube(big, np.linspace(*thick, len(big)), sides, 1, .8, lambda a, m: 1+.1*np.sin(3*a+5*m))
            for j in range(many):
                b = a+rng.uniform(-turn, turn)
                mid = self.limb(big[round((half+(1-half)*j/max(many-1, 1))*(len(big)-1))], (cos(b), sin(b), rng.uniform(*rise2)), rng.uniform(*long2), .45, 0, 5)
                self.tube(mid, np.linspace(*thick2, len(mid)), 6, 1, .8)
                ends.append(mid[1:])
        return ends

    def tufts(self, lobes, n, reach, size, heart, radii, droop=.5, dark=.38, hang=0., floor=None):
        """Twigs around the points `lobes`, darker towards `heart`, the middle of the crown."""
        rng = self.fine
        n, grow = self.few(n)
        for _ in range(n):
            lobe = lobes[rng.integers(len(lobes))]
            way = self.sphere()
            root = lobe+way*rng.uniform(.3, 1)**.5*reach
            if floor is not None:
                root[2] = max(root[2], floor)
            out = unit(root-heart+way*.6)
            depth = np.clip(np.linalg.norm((root-heart)/radii), .3, 1)
            k = rng.integers(4)
            long = rng.uniform(*size)*grow
            face = unit(out+rng.normal(0, .6, 3))
            cell = ((k % 2)*.5+.003, (k % 2)*.5+.497, (k//2)*.5+.002, (k//2)*.5+.498)
            self.card(root, unit(out*.7+rng.normal(0, .6, 3)+UP*hang), face, long, long, cell, droop, unit(out+UP*.25), rng.uniform(.85, 1.12)*(dark+.66*depth), 1)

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

    def lobed(self, at, angle, size, colour, lobes=5, deep=.35):
        """A broad leaf with lobes, like a vine's. It hangs from `at`."""
        t = np.linspace(-pi*.93, pi*.93, 41)
        r = size*(.62+.38*np.cos(t*.5))*(1-deep+deep*abs(np.cos(t*lobes/2)))
        mid = np.array(at)+np.array([sin(angle), cos(angle)])*size*.25
        self.draw.polygon([tuple(q) for q in (mid+np.stack([np.sin(t+angle)*r, np.cos(t+angle)*r], 1)*.6)*self.big], fill=self.tone(colour))
        for q in (-.8, 0, .8):
            self.line([at, mid+np.array([sin(angle+q), cos(angle+q)])*size*.4], size*.018, '#a3ad72')

    def image(self):
        """Clear texels take the colour of the nearest leaf, so no edge shows a dark line from afar."""
        a = np.array(self.sheet.resize((self.size, self.size), Image.LANCZOS))
        solid = a[..., 3] > 200
        near = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
        a[..., :3] = a[..., :3][tuple(near)]
        return Image.fromarray(a)


def cover(seed, tones, dark, long, wide, count, twig=None, size=1024):
    """A closed surface of small leaves that repeats at the edges. Returns the colour and the height."""
    rng = np.random.default_rng(seed)
    big = size*2
    sheet, high = Image.new('RGB', (big, big), tuple(int(c) for c in rgb(dark))), Image.new('L', (big, big), 0)
    draw, lift = ImageDraw.Draw(sheet), ImageDraw.Draw(high)
    if twig:
        for _ in range(500):
            a, q = rng.uniform(0, 2*pi), rng.uniform(0, big, 2)
            draw.line([tuple(q), tuple(q+np.array([cos(a), sin(a)])*big*.06)], fill=tuple(int(c) for c in rgb(twig)*rng.uniform(.5, .9)), width=6)
    for i in range(count):
        t, a, q = i/count, rng.uniform(0, 2*pi), rng.uniform(0, 1, 2)
        way, side = np.array([cos(a), sin(a)]), np.array([-sin(a), cos(a)])
        edge = np.array([-way*long/2, side*wide/2, way*long/2, -side*wide/2])
        edge = np.array([edge[0], edge[0]*.6+edge[1]*.85, edge[2]*.3+edge[1], edge[2], edge[2]*.3+edge[3], edge[0]*.6+edge[3]*.85])
        tone = tuple(int(c) for c in np.clip(rgb(rng.choice(tones))*(.45+.6*t)*rng.normal(1, .08), 0, 255))
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                at = q+(dx, dy)
                if (at > -long).all() and (at < 1+long).all():
                    shape = [tuple(v) for v in (at+edge)*big]
                    draw.polygon(shape, fill=tone)
                    lift.polygon(shape, fill=int(40+200*t))
    small = lambda im: np.array(im.resize((size, size), Image.LANCZOS), float)
    return small(sheet), small(high)/255*.5


def twig_sheet(seed, tones, back, stem, long, wide, pairs, size=2048, flowers=None, hang=0.):
    """Four twigs with leaves in pairs. `flowers` is (colours, size, share of the tips, pictures that have them).

    `hang` turns the leaves towards the tip of the twig.
    """
    s = Leaves(seed, size)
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
                    s.blade(at, lean+q*rng.uniform(.35, .95)*(1-hang), long*rng.uniform(.75, 1.05), wide, rng.choice(tones) if rng.random() < .72 else back, rng.normal(0, .15), .5)
            if flowers and k in flowers[3] and rng.random() < flowers[2]:
                tone, tip = rng.choice(flowers[0]), start+way*(reach-long*.8)
                for petal in range(5):
                    s.blade(tip, petal*2*pi/5+rng.normal(0, .15), flowers[1], flowers[1]*.75, tone, full=.6)
    return s.image()


def save(path, name, p, wood, leaf, glow=None):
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
    count, images, textures, looks = 0, [], [], []
    small = lambda im: im.resize([s >> p.level for s in im.size], Image.LANCZOS) if p.level else im

    def texture(*a):
        images.append(picture(*a))
        textures.append(dict(source=len(images)-1, sampler=0))
        return dict(index=len(images)-1)
    for m, kind in enumerate(k for k in ('wood', 'leaf') if p.parts[k]):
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
        if kind == 'wood':
            colour, height = wood
            looks.append(dict(name='wood', normalTexture=texture(small(relief(height, 5)), 'JPEG'), pbrMetallicRoughness=dict(
                baseColorTexture=texture(small(Image.fromarray(np.uint8(np.clip(colour*1.11, 0, 255)))), 'JPEG'), metallicFactor=0, roughnessFactor=.92)))
        else:
            bright = np.array(leaf).astype(float)
            bright[..., :3] = np.clip(bright[..., :3]*1.11, 0, 255)  # 1.25 in light is about 1.11 in the numbers of the picture
            looks.append(dict(name='leaf', alphaMode='MASK', alphaCutoff=.4, doubleSided=True, pbrMetallicRoughness=dict(
                baseColorTexture=texture(small(Image.fromarray(np.uint8(bright))), 'PNG'), metallicFactor=0, roughnessFactor=.72)))
            if glow:  # a picture of what shines, and how strongly
                looks[-1].update(emissiveTexture=texture(small(glow[0]), 'JPEG'), emissiveFactor=[1, 1, 1], extensions={'KHR_materials_emissive_strength': dict(emissiveStrength=glow[1])})
    doc = dict(asset=dict(version='2.0', generator='scene-cli plant kit'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name=name)],
               meshes=[dict(name=name, primitives=prims)], materials=looks, samplers=[dict(magFilter=9729, minFilter=9987)],
               textures=textures, images=images, accessors=accessors, bufferViews=views)
    if glow:
        doc['extensionsUsed'] = ['KHR_materials_emissive_strength']
    blob.extend(b'\0'*(-len(blob) % 4))
    doc['buffers'] = [dict(byteLength=len(blob))]
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    path.write_bytes(struct.pack('<4sIIII', b'glTF', 2, 28+len(text)+len(blob), len(text), 0x4e4f534a)+text+struct.pack('<II', len(blob), 0x4e4942)+blob)
    everything = np.concatenate([q[0] for k in p.parts.values() for q in k])
    return count, everything.max(0)-everything.min(0)
