"""Make the map of Las Flores from plan.py: height.png, ground.png, scenes/*.png, map.json and map.png.

From the repository root:
    target/venv/bin/python tools/las_flores_map/build.py [folder]

The order matters: plain, mountains, valleys of the rivers, hills, level ground, lakes, roads that cut and fill, and the river beds
again. Then the fields, streets and the finer patches of the scenes. map.json is written last, from the finished terrain, and draw.py
makes the picture from the written files only.
"""
import json
from math import cos, hypot, radians, sin
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import binary_dilation, distance_transform_edt, gaussian_filter, gaussian_filter1d, label, map_coordinates
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra

import draw
import plan

HERE = Path(__file__).parent
STEP = plan.STEP
LOWEST, UNIT = -100, .1  # Height of grey 0, and metres for one grey.
GROUND = ['ocean', 'beach', 'river', 'swamp', 'forest', 'farmland', 'scrub', 'desert', 'rock', 'snow', 'urban', 'stones', 'pasture']
NAMES = dict(zip(GROUND, range(len(GROUND))))


# ---- Small tools.
def smooth(a, lo, hi):
    t = np.clip((a-lo)/(hi-lo), 0, 1)
    return t*t*(3-2*t)


class Grid:
    """A raster on the map: its north-west corner, metres for a pixel, and how many columns and rows."""
    def __init__(self, x0, z0, step, nx, nz):
        self.x0, self.z0, self.step, self.nx, self.nz = x0, z0, step, nx, nz

    def mesh(self):
        x, z = np.meshgrid(self.x0+(np.arange(self.nx)+.5)*self.step, self.z0+(np.arange(self.nz)+.5)*self.step)
        return x.astype('f4'), z.astype('f4')

    def pixel(self, x, z):
        return (np.asarray(x)-self.x0)/self.step-.5, (np.asarray(z)-self.z0)/self.step-.5

    def sample(self, h, line, order=1):
        col, row = self.pixel(line[:, 0], line[:, 1])
        return map_coordinates(h, [row, col], order=order, mode='nearest')

    def mask(self, polygons, holes=()):
        image = Image.new('1', (self.nx, self.nz))
        pen = ImageDraw.Draw(image)
        for shapes, value in ((polygons, 1), (holes, 0)):
            for p in shapes:
                pen.polygon([tuple(c) for c in np.stack(self.pixel(*np.array(p)[:, :2].T), 1)], fill=value)
        return np.array(image)

    def box(self, points, edge):
        """The rows and columns around some points, with `edge` metres more on each side."""
        col, row = self.pixel(*np.array(points, float).reshape(len(points), -1)[:, :2].T)
        e = edge/self.step+1
        cut = lambda a, n: slice(int(np.clip(a.min()-e, 0, n)), int(np.clip(a.max()+e+1, 0, n)))
        return cut(row, self.nz), cut(col, self.nx)

    def near(self, line, part=None):
        """For every pixel (of a part) the distance in metres to a line, and which of its points is the nearest."""
        rows, cols = part or (slice(0, self.nz), slice(0, self.nx))
        shape = rows.stop-rows.start, cols.stop-cols.start
        s = along(line)
        t = np.arange(0, s[-1], self.step*.6)
        col, row = self.pixel(np.interp(t, s, line[:, 0]), np.interp(t, s, line[:, 1]))
        col, row = np.rint(col).astype(int)-cols.start, np.rint(row).astype(int)-rows.start
        ok = (col >= 0) & (col < shape[1]) & (row >= 0) & (row < shape[0])
        if not ok.any():
            return np.full(shape, 1e6, 'f4'), np.zeros(shape, int)
        which = np.zeros(shape, 'i4')
        which[row[ok], col[ok]] = np.searchsorted(s, t[ok], side='right')
        far, (i, j) = distance_transform_edt(which == 0, return_indices=True)
        return (far*self.step).astype('f4'), np.maximum(0, which[i, j]-1)


MAP = Grid(plan.FRAME['x0'], plan.FRAME['z0'], STEP, (plan.FRAME['x1']-plan.FRAME['x0'])//STEP, (plan.FRAME['z1']-plan.FRAME['z0'])//STEP)


def noise(seed, size, grid=MAP):
    """Smooth noise between about -1 and 1 over a grid. `size` is the metres between two random values."""
    rng = np.random.default_rng(seed)
    k = size/grid.step
    small = rng.uniform(-1, 1, (int(grid.nz/k)+5, int(grid.nx/k)+5)).astype('f4')
    q = 4 if k > 8 else 1  # Coarse noise is made small and enlarged, which is much faster.
    at = np.meshgrid(np.arange(grid.nz//q+2)*q/k+1, np.arange(grid.nx//q+2)*q/k+1, indexing='ij')
    part = map_coordinates(small, at, order=3 if q > 1 else 1, mode='nearest')*(1.5 if q > 1 else 1.2)
    return enlarge(part, q, (grid.nz, grid.nx)) if q > 1 else part[:grid.nz, :grid.nx]


def enlarge(a, q, shape):
    """Values at every q-th pixel, and straight lines between them."""
    def one(a, n):
        t = np.arange(n)/q
        i = t.astype(int)
        u = (t-i).astype('f4')[:, None]
        return a[i]*(1-u)+a[np.minimum(i+1, len(a)-1)]*u
    return one(one(a, shape[0]).T, shape[1]).T


def curve(points, step=20):
    """A smooth line through every point (Catmull-Rom), with a point about every `step` metres. Extra columns go along."""
    p = np.array(points, float)
    closed = np.allclose(p[0], p[-1])
    before, after = (p[-2], p[1]) if closed else (2*p[0]-p[1], 2*p[-1]-p[-2])
    q = np.vstack([before, p, after])
    out = []
    for a, b, c, d in zip(q, q[1:], q[2:], q[3:]):
        n = max(1, int(hypot(*(c-b)[:2])/step))
        t = np.arange(n)[:, None]/n
        # Short tangents next to short pieces, so that the line does not overshoot.
        size = hypot(*(c-b)[:2])
        m1 = (c-a)*size/max(1, hypot(*(b-a)[:2])+size)
        m2 = (d-b)*size/max(1, hypot(*(d-c)[:2])+size)
        out.append((2*t**3-3*t**2+1)*b+(t**3-2*t**2+t)*m1+(3*t**2-2*t**3)*c+(t**3-t**2)*m2)
    return np.vstack(out+[p[-1:]])


def inside(x, z, ring):
    p = np.array(ring)
    q = np.roll(p, -1, 0)
    with np.errstate(divide='ignore', invalid='ignore'):
        hit = ((p[:, 1] > z) != (q[:, 1] > z)) & (x < (q[:, 0]-p[:, 0])*(z-p[:, 1])/(q[:, 1]-p[:, 1])+p[:, 0])
    return hit.sum() % 2 == 1


def along(line):
    return np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line[:, :2], axis=0).T))])


def wobble(line, size, seed):
    """Move a line sideways by up to about `size` metres. The ends stay."""
    s = along(line)
    rng = np.random.default_rng(seed)
    knots = np.linspace(0, s[-1], max(4, int(s[-1]/260)))
    side = PchipInterpolator(knots, rng.uniform(-size, size, len(knots)))(s)*np.minimum(1, np.minimum(s, s[-1]-s)/250)
    way = np.gradient(line[:, :2], axis=0)
    way /= np.hypot(*way.T)[:, None]+1e-9
    line = line.copy()
    line[:, :2] += np.stack([-way[:, 1], way[:, 0]], 1)*side[:, None]
    return line


def area(p):
    x, z = np.array(p)[:, :2].T
    return abs(np.dot(x, np.roll(z, 1))-np.dot(z, np.roll(x, 1)))/2


def crossings(a, b):
    """Where line a crosses line b: (index in a, x, z, sine of the angle, index in b)."""
    out = []
    p, r = a[:-1, :2], np.diff(a[:, :2], axis=0)
    low, high = a[:, :2].min(0)-60, a[:, :2].max(0)+60
    for j in np.nonzero(((b[:-1, :2] > low) & (b[:-1, :2] < high)).all(1))[0]:
        q, s = b[j, :2], b[j+1, :2]-b[j, :2]
        cross = r[:, 0]*s[1]-r[:, 1]*s[0]
        with np.errstate(divide='ignore', invalid='ignore'):
            t = ((q-p)[:, 0]*s[1]-(q-p)[:, 1]*s[0])/cross
            u = ((q-p)[:, 0]*r[:, 1]-(q-p)[:, 1]*r[:, 0])/cross
        for i in np.nonzero((t >= 0) & (t < 1) & (u >= 0) & (u < 1))[0]:
            out.append((int(i), *(p[i]+t[i]*r[i]), abs(cross[i])/(hypot(*r[i])*hypot(*s)+1e-9), j))
    return out


# ---- Terrain.
def rivers(coast):
    """Every stream as rows of x, z, water level without dams, width. They bend a little more than the plan says."""
    out = {}
    main = wobble(curve(plan.RIVER), 60, 11)
    east = wobble(curve(plan.EAST), 45, 12)
    end = int(np.hypot(*(main[:, :2]-plan.EAST_ENDS).T).argmin())  # Where the east branch comes in.
    east = np.vstack([east, curve([east[-1], (*main[end, :2], main[end, 2], 32)])[1:]])

    out['rio_de_las_flores'] = ('Río de las Flores', main, None)
    out['brazo_este'] = ('Río de las Flores, Brazo Este', east, 'rio_de_las_flores')
    for name, points, title in zip(('delta_oeste', 'delta_centro', 'delta_este'), plan.DELTA, ('Delta, Boca Oeste', 'Delta, Boca Central', 'Delta, Boca Este')):
        out[name] = (title, curve([tuple(main[-1, :3])+(70,)]+points), 'rio_de_las_flores')
    for _, line, _ in out.values():
        s = along(line)
        line[:, 2] = np.minimum.accumulate(gaussian_filter(np.minimum.accumulate(line[:, 2]), 2, mode='nearest'))-s*1e-5
    for name in ('delta_oeste', 'delta_centro', 'delta_este'):
        title, line, into = out[name]
        line = line[line[:, 1] < np.interp(line[:, 0], *coast.T)+45]  # The mouth.
        out[name] = title, line, into
        line[:, 2] = np.clip(line[:, 2]-line[0, 2]+out['rio_de_las_flores'][1][-1, 2], 0, None)
    return out


def depth(width):
    return np.clip(width*.045, .6, 5)


def mountains(x, z, base, lines):
    """Heights from the foot of the mountains to the north edge, as running water leaves them.

    On a coarse grid every cell drains to one neighbour, down to a river or to the plain. The more land drains through a cell, the
    flatter it is there. That gives valleys that join, and ridges between them. A few rounds bring the mean height to plan.RISE.
    """
    k = 4  # 80 m for a cell.
    size = STEP*k
    x, z, base = (a[k//2::k, k//2::k] for a in (x, z, base))
    foot = PchipInterpolator(*np.array(plan.FOOT, float).T)(x[0])[None, :]
    share = np.clip((foot-z)/(foot-plan.FRAME['z0']), 0, 1)
    goal = base+PchipInterpolator(*np.array(plan.RISE, float).T)(share)
    inside = share > 0
    roots = np.where(binary_dilation(inside) & ~inside, base, np.nan)
    for name in ('rio_de_las_flores', 'brazo_este'):
        line = lines[name][1]
        col, row = ((line[:, 0]-MAP.x0)//size).astype(int), ((line[:, 1]-MAP.z0)//size).astype(int)
        ok = (row >= 0) & (row < len(z)) & (col < x.shape[1])
        roots[row[ok], col[ok]] = np.where(inside[row[ok], col[ok]], line[ok, 2], np.nan)
    for points in plan.BENCHES:
        line = curve(points)
        col, row = ((line[:, 0]-MAP.x0)//size).astype(int), ((line[:, 1]-MAP.z0)//size).astype(int)
        roots[row, col] = np.where(np.isfinite(roots[row, col]), roots[row, col], line[:, 2])
    number = np.full(x.shape, -1)
    used = inside | np.isfinite(roots)
    n = used.sum()
    number[used] = np.arange(n)
    low, high, far = [], [], []
    for dr, dc in ((0, 1), (1, 0), (1, 1), (1, -1), (1, 2), (2, 1), (2, -1), (1, -2)):
        a = number[:x.shape[0]-dr, max(0, -dc):x.shape[1]-max(0, dc)].ravel()
        b = number[dr:, max(0, dc):x.shape[1]-max(0, -dc)].ravel()
        ok = (a >= 0) & (b >= 0)
        low += [a[ok], b[ok]]
        high += [b[ok], a[ok]]
        far += [np.full(ok.sum(), hypot(dr, dc)*size)]*2
    low, high, far = map(np.concatenate, (low, high, far))
    level, start = roots[used], np.nonzero(np.isfinite(roots[used]))[0]
    hard = np.exp(.5*np.random.default_rng(20).normal(size=n))*np.exp(.5*(noise(21, 2600)+.6*noise(22, 900))[k//2::k, k//2::k][used])
    steep, drains = .5*hard, np.ones(n)
    for _ in range(6):
        cost = np.minimum(steep*drains**-.42, .8)[high]*far+1e-3
        graph = coo_matrix((np.append(cost, level[start]+1), (np.append(low, np.full(len(start), n)), np.append(high, start))), (n+1, n+1)).tocsr()
        top, down = dijkstra(graph, indices=n, return_predecessors=True)
        drains = np.ones(n+1)
        order, down_, count = np.argsort(top)[::-1].tolist(), down.tolist(), [1]*(n+1)
        for i in order:
            if down_[i] >= 0:
                count[down_[i]] += count[i]
        drains = np.array(count[:n], float)
        h = goal.copy()
        h[used] = top[:n]-1
        fix = (gaussian_filter(goal-base, 12)+15)/(gaussian_filter(h-base, 12)+15)
        steep *= np.clip(fix[used], .4, 2.5)
    h = gaussian_filter(h, .75)
    row, col = np.meshgrid((np.arange(MAP.nz, dtype='f4')+.5)/k-.5, (np.arange(MAP.nx, dtype='f4')+.5)/k-.5, indexing='ij')
    at = row+1.6*noise(23, 1100), col+1.6*noise(26, 1100)  # Bent a little, so that no ridge follows the grid.
    return map_coordinates(h.astype('f4'), at, order=3, mode='nearest').astype('f4'), enlarge(share.astype('f4'), k, (MAP.nz, MAP.nx))


def relief(x, z, coast, lines):
    """Heights before water and people: coast, plain, desert and mountains."""
    inland = np.interp(x[0], coast[:, 0], coast[:, 1]).astype('f4')[None, :]-z
    island = MAP.mask([curve(plan.ISLAND+plan.ISLAND[:1])])
    solid = (inland > 0) | island
    shore = (distance_transform_edt(solid)-distance_transform_edt(~solid)).astype('f4')*STEP
    far = np.clip(inland, 0, 30000)
    base = PchipInterpolator(*np.array(plan.PROFILE, float).T)(far).astype('f4')
    low = PchipInterpolator([0, 300, 2000, 6000, 9000, 30000], [1.5, 3.5, 6, 9, 14, 40])(far).astype('f4')  # The swamps.
    base += (low-base)*(1-smooth(x, -17500, -15300))
    dry = smooth(x, 25500, 31000)
    base += dry*95*smooth(inland, 60, 2500)
    soft = .6*noise(40, 1300)+.3*noise(41, 500)+.1*noise(42, 200)
    wild = smooth(x, 9000, 20000)*smooth(z, -2500, 1500)+dry  # Dunes and dry hills in the south-east.
    base += soft*(np.interp(base, [0, 20, 40, 100], [.5, 1.2, 3, 8])+wild*11*smooth(inland, 300, 1500))
    high, share = mountains(x, z, base, lines)
    w = smooth(share, .002, .05)
    height = base*(1-w)+high*w
    height += smooth(share, .1, .5)*(14*(1-2*abs(noise(24, 340)))+7*(1-2*abs(noise(25, 160))))
    for points in plan.BENCHES:  # A level floor for the road.
        line = curve(points)
        part = MAP.box(line, 500)
        far, k = MAP.near(line, part)
        w = 1-smooth(far, 50, 380)
        height[part] = height[part]*(1-w)+(line[k, 2]+far*.08)*w
    for a, b, top in plan.CLIFFS:
        edge = smooth(x, a, a+700)*(1-smooth(x, b-500, b))
        height = np.maximum(height, edge*top*smooth(shore, 15, 130)*(1-smooth(shore, 250, 1800))*(1+.25*soft))
    for _, px, pz, top in plan.PEAKS:
        height += top*np.exp(-np.hypot(x-px, z-pz)/330)
    height = np.where(height > 2450, 2450+500*np.tanh((height-2450)/500), height)
    _, hx, hz, rx, rz, top = plan.HILLS[0]
    dune = 1.2+4*smooth(shore, 0, 200)+top*(1-smooth(np.hypot((x-hx)/rx, (z-hz)/rz), 0, 1))*(1+.15*soft)
    height = np.where(island & (inland < 0), dune, height)
    height = np.where(solid, np.maximum(height*smooth(shore, -40, 60), .6), 0)
    deepest = np.minimum(inland.min(0, keepdims=True), -200)
    sea = -60*np.clip(np.minimum(-shore/1500, inland/deepest*2.2), 0, 1)**.8-.6
    height = np.where(solid, height, np.maximum(sea*(1+.06*soft), -75))
    a, b, c, e, deep = plan.BASIN
    basin = smooth(x, a-120, a)*(1-smooth(x, c, c+120))*smooth(z, b-60, b)*(1-smooth(z, e, e+200))
    return np.where(solid, height, np.minimum(height, height+(deep-height)*basin)).astype('f4'), solid, shore, inland, island


def valleys(height, lines):
    """Blend the land into the valleys. Near a stream the land is a little above the water. The farms have a broad flat floor."""
    for name, (_, line, _) in reversed(list(lines.items())):
        part = MAP.box(line, 3300)
        far, k = MAP.near(line, part)
        water, width = line[k, 2].astype('f4'), line[k, 3].astype('f4')
        off = np.maximum(0, far-width/2)
        wide = name == 'rio_de_las_flores'
        bank = water+np.interp(water, [0, 2, 8], [.6, 1.6, 2.6])+off*np.interp(water, [0, 30, 60, 300, 900], [.002, .0042 if wide else .006, .015, .12, .3])
        reach = np.interp(water, [0, 2, 30, 70, 300, 900], [1500, 3200, 3200, 700, 280, 260] if wide else [260, 300, 420, 420, 280, 260])
        bank, weight = gaussian_filter(bank, 4), gaussian_filter(1-smooth(off, 25, reach), 2)
        h = height[part]
        height[part] = np.where(h > -.3, h*(1-weight)+bank*weight, h)
    return height


def mound(x, z, hill, flat=.15):
    _, hx, hz, rx, rz, high = hill
    return high*(1-smooth(np.hypot((x-hx)/rx, (z-hz)/rz), flat, 1.05))


def beds(height, lines):
    wet = np.zeros(height.shape, bool)
    for name, (_, line, _) in lines.items():
        part = MAP.box(line, 200)
        far, k = MAP.near(line, part)
        water, width = line[k, 2], line[k, 3]
        inside = far < np.maximum(width/2, STEP*1.05)
        height[part] = np.where(inside, np.minimum(height[part], water-(5.2 if name.startswith('delta') else depth(width))), height[part])
        wet[part] |= inside
    return height.astype('f4'), wet


def level(grid, height, x, z, rx, rz, high, soft):
    """Make a rectangle of ground level, with a soft edge."""
    part = grid.box([(x-rx, z-rz), (x+rx, z+rz)], soft)
    gx = grid.x0+(np.arange(part[1].start, part[1].stop)+.5)*grid.step
    gz = grid.z0+(np.arange(part[0].start, part[0].stop)+.5)*grid.step
    off = np.hypot(np.maximum(0, abs(gx-x)-rx)[None, :], np.maximum(0, abs(gz-z)-rz)[:, None])
    w = 1-smooth(off, 0, soft)
    height[part] = height[part]*(1-w)+high*w


def lake(height, item, line):
    """Flood the valley behind a dam up to its level. Returns the water as a mask."""
    barrier = MAP.near(np.array(item['wall'], float))[0] < STEP*1.2
    dam = np.array(item['wall'], float).mean(0)
    up = line[:int(np.hypot(*(line[:, :2]-dam).T).argmin())]
    up = up[along(up) < along(up)[-1]-60]
    parts, _ = label((height < item['level']) & ~barrier)
    col, row = np.rint(MAP.pixel(*up[-1, :2])).astype(int)
    water = parts == parts[row, col]
    size = water.sum()*STEP**2/1e6
    assert parts[row, col] and size < 2.5, f'{item["id"]} leaks: {size:.1f} km2'
    return water


def outline(water):
    """The longest edge of a mask as a smooth closed line."""
    m = np.pad(gaussian_filter(water.astype('f4'), 1) > .5, 1)
    steps = {}
    for dr, dc, a, b in ((-1, 0, (0, 0), (0, 1)), (0, 1, (0, 1), (1, 1)), (1, 0, (1, 1), (1, 0)), (0, -1, (1, 0), (0, 0))):
        edge = m & ~np.roll(m, (-dr, -dc), (0, 1))
        for r, c in zip(*np.nonzero(edge)):
            steps.setdefault((r+a[0], c+a[1]), []).append((r+b[0], c+b[1]))
    best = []
    while steps:
        here = start = min(steps)
        ring = []
        while here in steps:
            ring.append(here)
            nexts = steps[here]
            here = nexts.pop()
            if not nexts:
                del steps[ring[-1]]
            if here == start:
                break
        best = max(best, ring, key=len)
    p = np.array(best, float)
    p = np.stack([gaussian_filter(p[:, k], 1.5, mode='wrap') for k in (1, 0)], 1)[::2]
    return [((c-1)*STEP+MAP.x0, (r-1)*STEP+MAP.z0) for c, r in p]


# ---- Roads.
def route(height, close, a, b, most):
    """The cheapest way from a to b over the hills. Steep steps and the land `close` to water cost a lot."""
    cell = 120 if most > .12 else 80  # Wider bends in the mountains, so that the road does not undercut itself.
    k = cell//STEP
    r = 900+.25*hypot(b[0]-a[0], b[1]-a[1])
    lo = np.maximum(0, [(min(a[1], b[1])-r-MAP.z0)//cell, (min(a[0], b[0])-r-MAP.x0)//cell]).astype(int)
    hi = np.minimum([MAP.nz//k, MAP.nx//k], [(max(a[1], b[1])+r-MAP.z0)//cell, (max(a[0], b[0])+r-MAP.x0)//cell]).astype(int)
    part = np.s_[lo[0]*k:hi[0]*k, lo[1]*k:hi[1]*k]
    shape = tuple(hi-lo)
    blocks = lambda m: m[part].reshape(shape[0], k, shape[1], k)
    h, wet = blocks(height).mean((1, 3)), blocks(close).max((1, 3))
    number = np.arange(h.size).reshape(shape)
    rows, cols, costs = [], [], []
    for dr, dc in ((0, 1), (1, 0), (1, 1), (1, -1), (1, 2), (2, 1), (2, -1), (1, -2), (1, 3), (3, 1), (3, -1), (1, -3), (2, 3), (3, 2), (3, -2), (2, -3)):
        p = np.s_[:shape[0]-dr, max(0, -dc):shape[1]-max(0, dc)]
        q = np.s_[dr:, max(0, dc):shape[1]-max(0, -dc)]
        size = hypot(dr, dc)*cell
        grade = np.abs(h[q]-h[p])/size
        cost = size*(1+(grade/most*1.5)**2)+2500*(wet[p] | wet[q])+np.where(grade > most*.68, size*80*(grade/most), 0)
        rows += [number[p].ravel(), number[q].ravel()]
        cols += [number[q].ravel(), number[p].ravel()]
        costs += [cost.ravel()]*2
    graph = coo_matrix((np.concatenate(costs), (np.concatenate(rows), np.concatenate(cols))), (h.size, h.size)).tocsr()
    node = lambda p: number[int((p[1]-MAP.z0)//cell-lo[0]), int((p[0]-MAP.x0)//cell-lo[1])]
    _, back = dijkstra(graph, indices=node(a), return_predecessors=True)
    way = [node(b)]
    while way[-1] != node(a):
        way.append(back[way[-1]])
    way = np.array(way[::-1])
    line = np.stack([(way % shape[1]+lo[1]+.5)*cell+MAP.x0, (way//shape[1]+lo[0]+.5)*cell+MAP.z0], 1)[1:-1]
    line = np.vstack([a, line, b])
    for _ in range(2):  # Round the corners.
        line = np.vstack([line[:1], np.stack([.75*line[:-1]+.25*line[1:], .25*line[:-1]+.75*line[1:]], 1).reshape(-1, 2), line[-1:]])
    line = even(line)
    k = np.arange(len(line))
    inner = np.clip(np.minimum(k, k[::-1])/12, 0, 1)[:, None]  # The ends stay.
    return gaussian_filter1d(line, 1.2 if most > .12 else 9, axis=0, mode='nearest')*inner+line*(1-inner)


def even(line, step=20):
    s = along(line)
    t = np.linspace(0, s[-1], max(2, int(round(s[-1]/step))+1))
    return np.stack([np.interp(t, s, line[:, k]) for k in range(line.shape[1])], 1)


def grading(y, s, most):
    """Half cut and half fill, so that no piece is steeper than `most`."""
    low, high = y.copy(), y.copy()
    for order in (range(1, len(y)), range(len(y)-2, -1, -1)):
        for i in order:
            j = i-1 if order.step > 0 else i+1
            run = abs(s[i]-s[j])*most
            low[i], high[i] = min(low[i], low[j]+run), max(high[i], high[j]-run)
    return (low+high)/2


def build_roads(height, lines, water):
    roads, bridges = [], []
    close = distance_transform_edt(~water) < 5
    for name, title, kind, free, points in plan.ROADS:
        width, most = plan.CLASSES[kind]
        if free:
            line, busy = np.array(points[:1], float), close.copy()
            for a, b in zip(points, points[1:]):
                leg = route(height, busy, a, b, most)
                line = np.vstack([line, leg[1:]])
                col, row = np.rint(MAP.pixel(*leg.T)).astype(int)
                for i, j in np.ndindex(5, 5):  # The next leg keeps away from this one.
                    busy[np.clip(row+i-2, 0, MAP.nz-1), np.clip(col+j-2, 0, MAP.nx-1)] = True
        else:
            line = curve(points)
        line = even(line)
        if kind == 'highway' and free:  # Wide bends, but not where another road comes in.
            ends = np.array([q for r in plan.ROADS for q in (r[4][0], r[4][-1]) if r[0] != name], float)
            off = np.hypot(line[:, None, 0]-ends[:, 0], line[:, None, 1]-ends[:, 1]).min(1)
            keep = np.minimum(off, np.hypot(*(line-line[-1]).T))[:, None]
            line += (gaussian_filter1d(line, 16, axis=0, mode='nearest')-line)*smooth(keep, 150, 900)
            line = even(line)
        s = along(line)
        y = MAP.sample(height, line)
        skip = np.zeros(len(line), bool)
        decks = []
        for stream, (_, course, _) in lines.items():
            for i, x, z, sine, j in crossings(line, course):
                half = course[j, 3]/2/max(sine, .35)+35
                deck = course[j, 2]+5
                here = abs(s-s[i]) <= half+STEP
                skip |= here
                decks.append((s[i], half, deck))
                title_b = plan.BRIDGE_NAMES.get((name, stream), f'Puente de {title}')
                bridges.append(dict(id=f'puente_{len(bridges)+1}', name=title_b, road=name, river=stream, x=round(x, 1), z=round(z, 1), length=round(2*half), water=round(course[j, 2], 1)))
        y[skip] = np.interp(s[skip], s[~skip], y[~skip])
        y = gaussian_filter(grading(gaussian_filter(y, 3, mode='nearest'), s, most*.86), 2, mode='nearest')
        pins = []  # Where this road meets one that is there already, it has the same height.
        for r in roads:
            for mine in (0, -1):
                j = int(np.hypot(*(r['line'][:, :2]-line[mine]).T).argmin())
                if hypot(*(r['line'][j, :2]-line[mine])) < 40:
                    pins.append((s[mine], r['line'][j, 2]))
                i = int(np.hypot(*(line-r['line'][mine, :2]).T).argmin())
                if hypot(*(line[i]-r['line'][mine, :2])) < 40:
                    pins.append((s[i], r['line'][mine, 2]))
        for at, high in pins:
            y = np.clip(y, high-abs(s-at)*most*.86, high+abs(s-at)*most*.86)
        for at, half, deck in decks:
            y = np.maximum(y, deck-np.maximum(0, abs(s-at)-half)*most*.8)
        roads.append(dict(id=name, name=title, kind=kind, width=width, closed=bool(np.allclose(line[0], line[-1])), line=np.column_stack([line, y]), skip=skip))
        # Cut and fill, but leave the water and the bridges as they are.
        part = MAP.box(line, 140)
        far, k = MAP.near(line, part)
        w = (1-smooth(far, width/2+STEP*.7, width/2+(45 if kind == 'mountain' else 75)))*~skip[np.minimum(k, len(skip)-1)]*~water[part]
        height[part] = height[part]*(1-w)+y[k]*w
    # Later roads move the ground of earlier ones a little, so read the ground again.
    for r in roads:
        line, skip = r['line'], r['skip']
        ground = gaussian_filter(MAP.sample(height, line), 1.5, mode='nearest')
        keep = ~skip & (abs(ground-line[:, 2]) < (10 if r['kind'] == 'mountain' else 6))
        line[keep, 2] = .3*line[keep, 2]+.7*ground[keep]
        line[:, 2] = gaussian_filter1d(line[:, 2], 2 if r['kind'] == 'mountain' else 1, mode='nearest')
    return height, roads, bridges


# ---- Ground.
def farms(x, z, inland, lines):
    """Where the fields are: 1 in the middle of the valley, and falling to 0 at its edges."""
    def reach(line, wide):
        out = np.zeros(x.shape, 'f4')
        part = MAP.box(line, wide*1.3)
        out[part] = np.maximum(0, 1.25-MAP.near(line, part)[0]/wide)
        return out
    river = lines['rio_de_las_flores'][1]
    line = river[(river[:, 1] > -7000) & (river[:, 0] > 4300)]
    strip = np.zeros(x.shape, 'f4')
    part = MAP.box(line, 3200)
    far, k = MAP.near(line, part)
    above = z[part] < line[k, 1]  # North of the river the strip is narrow, because the plains begin there.
    strip[part] = np.maximum(0, 1.25-far/np.where(above, np.interp(x[part], [15000, 19500], [630, 1900]), np.interp(x[part], [5000, 9000, 15000, 19500], [1500, 1350, 1500, 2600])))
    north = reach(river[(river[:, 1] > -13000) & (river[:, 1] < -7000)], 1500)
    old = plan.OLD_SCENE
    field = np.maximum.reduce([strip, north, np.maximum(0, 1.25-np.hypot((x-old['x'])/1.15, z-old['z']-300)/3100)])
    field = gaussian_filter(field, 7)  # Round where two of them meet.
    return field*(1-smooth(x, 24300, 28500)*.9)*smooth(x, 2450, 2900)*smooth(inland, 250, 1100)


def stones(line):
    """Width of the pale bed of stones around the water of a river. In the old town its banks are built up, so it is narrow."""
    old = plan.OLD_SCENE
    open_ = smooth(np.hypot(line[:, 0]-old['x']-300, line[:, 1]-old['z']-500), 1300, 2600)
    return line[:, 3]*(1.5+(3.2*(1-smooth(line[:, 2], 60, 250))+.8)*open_)


def cover(height, x, z, shore, inland, island, water, lakes, lines, zones, parts, belts, roads):
    """What covers the ground. Every border between two kinds is torn by the same noise, so one thins out into the other."""
    t = .45*noise(60, 1100)+.3*noise(61, 380)+.25*noise(62, 130)+.3*noise(65, 45)
    t2 = .5*noise(63, 800)+.35*noise(64, 240)+.2*noise(66, 50)
    wide = .6*noise(67, 5200)+.4*noise(68, 2300)
    gz, gx = np.gradient(gaussian_filter(height, .7), STEP)
    slope = np.hypot(gx, gz)
    g = np.full(height.shape, NAMES['scrub'], 'u1')
    wood = np.interp(x, [-34000, -17500, -11500, -8300, 16000, 24000], [1.7, 1.25, .3, -.3, -.7, -1]).astype('f4')+.5*smooth(height, 70, 350)*(1-smooth(height, 1500, 2100))*(1-smooth(x, -9000, 6000))+.28*wide
    g[wood+.6*t > .62] = NAMES['forest']
    sand = np.interp(x, [-10000, -7000, 2500, 9000], [-1, .25, .8, 1.6]).astype('f4')-1.1*smooth(height, 1750, 2150)+.3*wide
    g[sand+.5*t > .5] = NAMES['desert']
    for hill in plan.HILLS[4:]:  # The coastal hills are green when there is fog.
        g[mound(x, z, hill, 0)/hill[5]+.35*t2 > .5] = NAMES['scrub']
    wet_wood = np.interp(x, [-30000, -22000, -17500, -15000, -13000], [-.2, .3, .42, -.25, -2]).astype('f4')-(height-9)/14-1.1*(1-smooth(inland, 1100, 2500))+.5*(1-smooth(np.hypot(x+18050, z+10090), 300, 900))
    g[(wet_wood+.75*t2 > .25) & (height < 24) & (shore > 250)] = NAMES['swamp']
    field = farms(x, z, inland, lines)
    g[field+.05*wide > .42] = NAMES['farmland']  # A clean edge: the canal runs there, and behind it is sand.
    line = lines['brazo_este'][1]
    east, part = np.full(x.shape, 1e6, 'f4'), MAP.box(line, 500)
    east[part] = MAP.near(line, part)[0]
    g[(east < 90+60*t) & (height < 260) & (x > 24800)] = NAMES['farmland']
    brown = smooth(x, -11000, 4000)*smooth(height, 230, 520)*(1-smooth(height, 1800, 2200))  # Bare foothills, but not in the forest.
    g[brown+.35*t > .55] = NAMES['rock']
    g[(height > 2250+200*t+150*wide) | ((slope > .74+.12*t) & (height > 250))] = NAMES['rock']
    g[(x > 25000) & (slope > .42)] = NAMES['rock']
    dam = plan.LAKES[0]['wall']
    g[(np.hypot(x-np.mean(dam, 0)[0], z-np.mean(dam, 0)[1]) < 520*(1+.4*t)) & (slope > .2)] = NAMES['rock']
    g[height+260*noise(69, 130)+200*t2-500*np.maximum(0, slope-.5) > 2560] = NAMES['snow']
    old = plan.OLD_SCENE
    town = np.hypot((x-old['x']-250)/1.3, z-old['z']-280)
    g[parts['vieja_las_flores'] & (town < 1080+520*t2)] = NAMES['urban']
    road = MAP.near(np.array(next(r['line'] for r in roads if r['id'] == 'carretera_del_valle')))[0]
    dry = parts['llanos'] | parts['afueras'] & (t2 > np.interp(x, [15000, 17000], [-.6, .6]))
    g[dry & (g != NAMES['farmland'])] = NAMES['pasture']
    # Houses begin slowly: more of them the nearer to the old town and to the road.
    g[parts['afueras'] & (t2 < np.interp(x, [15200, 16300, 17200], [-1, 0, 1])-road/1500)] = NAMES['urban']
    g[parts['zona_industrial_del_puerto'] & (t2 < .7)] = NAMES['urban']
    share = dict(city=1.15, central=.95, north=.02, northeast=.2, industrial=.72, port=-9, southeast=-9, pacific=.12, south=-9, los_andes=-9, far_south=-9)
    for name, inside in zones.items():
        g[inside & (t2 < share[name]) & (height < 400)] = NAMES['urban']
    for line, wide in belts:  # Green land between the centre and its suburbs.
        part = MAP.box(line, 2*wide)
        g[part][MAP.near(line, part)[0] < wide*(1+.5*t2[part])] = NAMES['forest']
    spots = [p for places in plan.PLACES.values() for p in places]
    for id_, px, pz, kind, _, _ in spots+plan.FARMS:
        size = dict(neighbourhood=330, industry=190, leisure=130, education=260, transport=120, commerce=160).get(kind, 0)
        if (id_, px, pz, kind) in [f[:4] for f in plan.FARMS]:
            size = 150 if kind == 'neighbourhood' else 85
        size = 300 if id_.startswith('aeropuerto') else size
        size = 190 if id_ == 'san_pedro_de_los_pescadores' else size  # A village in the desert.
        if id_ in ('linea_1_roja', 'rio_de_las_flores') or not size:
            continue
        part = MAP.box([(px, pz)], size*1.6)
        g[part][np.hypot(x[part]-px, z[part]-pz) < size*(1+.35*t[part])] = NAMES['urban']
    a, b = plan.RUNWAY['a'], plan.RUNWAY['b']
    off = np.hypot(np.maximum(0, abs(x-(a[0]+b[0])/2)-(b[0]-a[0])/2), np.maximum(0, abs(z-a[1])-40))
    g[(off < 190+230*t2+90*t) | (off < 60)] = NAMES['scrub']
    for id_ in ('parque_de_las_montanas', 'sierra_verde_park'):
        px, pz = next((p[1], p[2]) for p in spots if p[0] == id_)
        g[np.hypot((x-px)/1.5, z-pz) < 270*(1+.4*t)] = NAMES['forest']
    for _, lo, hi in plan.BEACHES:
        g[(shore > 0) & (shore < 90+25*t2) & (x > lo) & (x < hi) & (inland > 0)] = NAMES['beach']
    g[(shore > 0) & (shore < 45) & island] = NAMES['beach']
    g[parts['llanos'] & (road < 45)] = NAMES['pasture']  # The grass goes right up to the road.
    for name in ('rio_de_las_flores', 'brazo_este'):
        line = lines[name][1]
        part = MAP.box(line, 500)
        far, k = MAP.near(line, part)
        g[part][(far < stones(line)[k]/2*(1+.35*t[part])) & (x[part] > 2700)] = NAMES['stones']
    g[water | lakes] = NAMES['river']
    g[shore < 0] = NAMES['ocean']
    return g, slope


def kind_at(ground, p):
    """The kinds of ground at some points, as numbers."""
    col, row = MAP.pixel(*np.asarray(p, float).T)
    return ground[np.clip(np.rint(row).astype(int), 0, MAP.nz-1), np.clip(np.rint(col).astype(int), 0, MAP.nx-1)]


def runs(ok, least):
    """The first and last index of every row of True values that is long enough."""
    edge = np.flatnonzero(np.diff(np.concatenate([[0], ok.astype(int), [0]])))
    return [(a, b-1) for a, b in zip(edge[::2], edge[1::2]) if b-a >= least]


def place(u, v):
    """From metres along and across the valley to x and z, with a slow bend so that nothing is ruled."""
    f, a = plan.FIELDS, radians(plan.FIELDS['angle'])
    u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
    v2, u2 = v+150*np.sin(u/2900)+60*np.sin(u/1100+1), u+130*np.sin(v/1500+1)
    return np.stack([f['origin'][0]+u2*cos(a)+v2*sin(a), f['origin'][1]-u2*sin(a)+v2*cos(a)], -1)


def livestock(ground, roads, plains):
    """The plains: large fenced pastures, and in them the herds, a tank of water, and now and then a corral."""
    rng = np.random.default_rng(90)
    pastures, herds, tanks, corrals, fences = [], [], [], [], []
    dry = (ground == NAMES['pasture']) & ~binary_dilation(~plains, iterations=3)
    cuts = np.cumsum(rng.uniform(850, 1500, 20))-900
    kinds = [k[0] for k in plan.LIVESTOCK]
    clear = lambda p: min(np.hypot(*(r['line'][:, :2]-p).T).min() for r in roads) > 60
    for left, right in zip(cuts, cuts[1:]):
        edges = np.cumsum(rng.uniform(650, 1150, 14))-6500
        for top, bottom in zip(edges, edges[1:]):
            spots = place(*np.meshgrid(np.linspace(left, right, 9)[1:-1], np.linspace(top, bottom, 9)[1:-1])).reshape(-1, 2)
            ok = spots[kind_at(dry, spots) > 0]
            if len(ok) < .4*len(spots):
                continue
            n = int(rng.choice(len(kinds), p=[k[2] for k in plan.LIVESTOCK]))
            for line in (place(np.arange(left, right, 20.), top), place(left, np.arange(top, bottom, 20.)), place(right, np.arange(top, bottom, 20.)), place(np.arange(left, right, 20.), bottom)):
                fences += [rounded(line[[*range(i, j, 8), j]], 0) for i, j in runs(kind_at(dry, line) > 0, 4)]
            ring = np.vstack([place(np.linspace(left, right, 6), top), place(np.linspace(right, left, 6), bottom)])
            id_, km2 = f'potrero_{len(pastures)+1}', area(ring)*len(ok)/len(spots)/1e6
            pastures.append(dict(id=id_, animals=kinds[n], count=int(km2*plan.LIVESTOCK[n][3]), area_km2=round(km2, 2), polygon=rounded(np.vstack([ring, ring[:1]]), 0)))
            ok = ok[[clear(p) for p in ok]]
            picks = ok[rng.permutation(len(ok))[:4]]
            for p in picks[:2]:
                herds.append(dict(pasture=id_, animals=kinds[n], count=pastures[-1]['count']//2, x=int(p[0]), z=int(p[1])))
            for p in picks[2:3]:
                tanks.append(dict(pasture=id_, x=int(p[0]), z=int(p[1]), diameter=12))
            if rng.uniform() < .4:
                for p in picks[3:4]:
                    corrals.append(dict(pasture=id_, x=int(p[0]), z=int(p[1]), size=[60, 40]))
    shared = {json.dumps(f): f for f in fences}  # Neighbours have one fence between them.
    return dict(pastures=pastures, fences=[dict(points=f) for f in shared.values()], herds=herds, water_tanks=tanks, corrals=corrals)


def lone_houses(ground, roads):
    """Single houses where the outskirts begin: few at first, then more."""
    rng = np.random.default_rng(95)
    road = next(r['line'] for r in roads if r['id'] == 'carretera_del_valle')
    out = []
    for x in np.sort(14900+2900*rng.uniform(0, 1, 260)**.6):
        p = np.array([x, np.interp(x, road[:, 0], road[:, 1])+rng.choice([-1, 1])*(45+abs(rng.normal())*420)])
        away = min(np.hypot(*(r['line'][:, :2]-p).T).min()-r['width']/2 for r in roads)
        if away > 14 and GROUND[kind_at(ground, [p])[0]] in ('pasture', 'urban', 'desert', 'scrub') and all(hypot(h['x']-p[0], h['z']-p[1]) > 35 for h in out):
            out.append(dict(x=round(float(p[0]), 1), z=round(float(p[1]), 1), size=[int(rng.integers(8, 15)), int(rng.integers(7, 12))]))
    return out


def fields(ground, roads, old_town, lines):
    """Blocks of the fields with a crop each, the canals between them and the rows of trees along those."""
    rng = np.random.default_rng(70)
    f, crops = plan.FIELDS, plan.CROPS
    farm = NAMES['farmland']
    canals, trees, blocks = [], [], []

    def canal(line, name, width, number, kind='caña'):
        for i, j in runs(kind_at(ground, line) == farm, 12):
            canals.append(dict(id=f'acequia_{len(canals)+1}', name=name, width=width, points=rounded(line[i:j+1:4] if (j-i) % 4 == 0 else np.vstack([line[i:j:4], line[j:j+1]]))))
            if number % 2 == 0:
                trees.append(dict(kind=kind, points=rounded((line+(9+width, 9+width))[[i, (i+j)//2, j]])))

    cuts = np.concatenate([[0], np.cumsum(rng.uniform(1150, 1750, 60))])
    cuts = cuts[cuts < f['length']]
    v = np.arange(-f['half'], f['half'], 25.)
    u = np.arange(0, f['length'], 25.)
    # The two main canals run along the edge of the fields, the higher one in the north.
    wet = np.isin(ground, [farm, NAMES['stones'], NAMES['river']]) | old_town & (ground == NAMES['urban'])
    wet[:, :int((2900-MAP.x0)/STEP)] = False
    edge = even(np.array(outline(gaussian_filter(wet.astype('f4'), 9) > .5)))
    road = next(r['line'] for r in roads if r['id'] == 'carretera_del_valle')[:, :2]
    river = lines['rio_de_las_flores'][1]
    river = river[river[:, 1] > -7000][::-1]
    north = edge[:, 1] < np.interp(edge[:, 0], np.maximum.accumulate(river[:, 0]), river[:, 1])
    dry = (np.stack([kind_at(ground, edge+(dx, dz)) for dx in (-80, 0, 80) for dz in (-80, 0, 80)])[..., None] == [NAMES['desert'], NAMES['pasture']]).any((0, 2)) & (edge[:, 0] > 3100)
    for side, name in ((north, 'Acequia Mayor'), (~north, 'Acequia del Sur')):
        for i, j in runs(side & dry, 15):
            canals.append(dict(id=f'acequia_{len(canals)+1}', name=name, width=8, points=rounded(edge[i:j+1:4])))
            trees.append(dict(kind='caña', points=rounded(edge[i:j+1:8]+(0, 14 if name == 'Acequia Mayor' else -14))))
    for k, at in enumerate(cuts):
        canal(place(at, v), f'Acequia {k+1}', 4, k)
    names = list(crops)
    for left, right in zip(cuts, cuts[1:]):
        edges = [-f['half']]
        while edges[-1] < f['half']:
            new = edges[-1]+rng.uniform(170, 330)
            edges.append(new)
        for top, bottom in zip(edges, edges[1:]):
            parts = np.sort(rng.uniform(.12, .88, rng.integers(1, 6)))
            parts = left+(right-left)*np.concatenate([[0], [p for p, q in zip(parts, [0, *parts]) if p-q > .1], [1]])
            for p, q in zip(parts, parts[1:]):
                sea = 1-smooth((p+q)/2, plan.OLIVES*.6, plan.OLIVES*1.4)
                share = np.cumsum([c[2]*(1-sea)+c[3]*sea for c in crops.values()])
                crop = names[min(int(np.searchsorted(share/share[-1], rng.uniform())), len(names)-1)]
                inside = place(*np.meshgrid(np.linspace(p, q, 6)[1:-1], np.linspace(top, bottom, 6)[1:-1])).reshape(-1, 2)
                if (kind_at(ground, inside) == farm).mean() < .4:
                    continue
                ring = np.vstack([place(np.linspace(p, q, 4), top), place(np.linspace(q, p, 4), bottom)])
                blocks.append(dict(id=f'campo_{len(blocks)+1}', crop=crop, polygon=rounded(np.vstack([ring, ring[:1]]), 0)))
            if rng.uniform() < .3:
                line = place(np.arange(left, right, 25.), bottom)
                trees += [dict(kind='eucaliptos', points=rounded(line[[i, (i+j)//2, j]])) for i, j in runs(kind_at(ground, line) == farm, 12)]
    road = next(r['line'] for r in roads if r['id'] == 'carretera_del_valle')[:, :2]
    way = np.gradient(road, axis=0)
    side = road+np.stack([way[:, 1], -way[:, 0]], 1)/np.hypot(*way.T)[:, None]*24
    gaps = np.sin(np.arange(len(side))/9) > .8  # A few groups of trees on the north side of the road.
    trees += [dict(kind='molles', points=rounded(side[i:j+1:3])) for i, j in runs((kind_at(ground, side) == NAMES['pasture']) & gaps, 5)]
    return blocks, canals, trees


def streets(ground, zones, roads):
    """Streets of houses: two sets of lines in every district, along its avenues, cut off where the ground is not urban and at the roads."""
    out = []
    flat = plan.OLD_SCENE
    paved = np.ones(ground.shape, bool)
    for r in roads:
        col, row = np.rint(MAP.pixel(r['line'][:, 0], r['line'][:, 1])).astype(int)
        paved[row.clip(0, MAP.nz-1), col.clip(0, MAP.nx-1)] = False
    beside = distance_transform_edt(paved)*STEP < 30
    for n, (name, gap, first, second) in enumerate(plan.STREETS):
        rng = np.random.default_rng(300+n)
        zone = zones[name]
        rows, cols = np.nonzero(zone)
        middle = np.array([MAP.x0+cols.mean()*STEP, MAP.z0+rows.mean()*STEP])
        size = hypot(np.ptp(rows), np.ptp(cols))*STEP/2
        for turn in (first, second):
            way = np.array([sin(radians(turn)), -cos(radians(turn))])
            side = np.array([-way[1], way[0]])
            for at in np.arange(-size, size, gap*(1 if turn == first else 1.35)):
                line = middle+side*(at+rng.uniform(-.14, .14)*gap)+np.arange(-size, size, 20.)[:, None]*way
                ok = (kind_at(ground, line) == NAMES['urban']) & (kind_at(zone, line) > 0) & (kind_at(beside, line) == 0)
                ok &= (abs(line-(flat['x']+93, flat['z']+93)) > 290).any(1)  # The scene there has its own streets.
                ok &= rng.uniform(size=len(ok)//15+1).repeat(15)[:len(ok)] > .07
                out += [dict(district=name, points=rounded(line[[i, j]], 0)) for i, j in runs(ok, 6)]
    return out


# ---- The finer patches.
def patch(scene, height, ground, streams, roads):
    """The ground of one scene at plan.FINE metres for a pixel: the big map, with sharp roads, banks and the texture that it cannot hold."""
    (x0, z0), (wide, deep), edge, step = scene[3], scene[4], plan.PATCH_EDGE, plan.FINE
    grid = Grid(x0-edge, z0-edge, step, (wide+2*edge)//step, (deep+2*edge)//step)
    x, z = grid.mesh()
    coarse = MAP.sample(height, np.stack([x.ravel(), z.ravel()], 1), order=3).reshape(x.shape)
    h = coarse.copy()
    kinds = ground[np.clip(((z-MAP.z0)//STEP).astype(int), 0, MAP.nz-1), np.clip(((x-MAP.x0)//STEP).astype(int), 0, MAP.nx-1)]
    rough = np.array([dict(stones=.5, rock=2.2, snow=1.2, forest=.5, desert=.5, scrub=.35, swamp=.35, ocean=.3).get(k, .04) for k in GROUND], 'f4')[kinds]
    seed = sum(map(ord, scene[0]))
    texture = gaussian_filter(rough, 3)*(.6*noise(seed, 45, grid)+.3*noise(seed+1, 18, grid)+.1*noise(seed+2, 8, grid))
    calm = np.ones(x.shape, 'f4')
    for r in roads:
        line = r['line']
        far, k = grid.near(line)
        w = (1-smooth(far, r['width']/2+1, r['width']/2+14))*~r['skip'][np.minimum(k, len(line)-1)]*(h > 0)
        h = h*(1-w)+line[k, 2]*w
        calm = np.minimum(calm, 1-w)
    h += texture*calm
    for name, points in streams.items():
        line = np.array(points)
        far, k = grid.near(line)
        water, half = line[k, 2], line[k, 3]/2
        bed = water-np.maximum(.5, (water-line[k, 4]))*np.sqrt(np.clip(1-(far/half)**2, 0, 1))
        bank = np.maximum(h, water+np.minimum(1.5, (far-half)*.12))
        near = far < half+45
        h = np.where(far < half, np.minimum(bed, water-.1), np.where(near & (shore_side(water) | (h > 0)), bank, h))
    w = smooth(np.minimum.reduce([x-grid.x0, grid.x0+grid.nx*step-x, z-grid.z0, grid.z0+grid.nz*step-z]), 0, 60)
    h = coarse*(1-w)+h*w
    if scene[0] == 'terminal_vieja_las_flores':
        flat = plan.OLD_SCENE
        level(grid, h, flat['x']+93, flat['z']+93, 100, 97, flat['height'], 10)
        hill = mound(x, z, plan.OLD_HILL)
        h = np.maximum(h, np.where(z < flat['z']-18, flat['height']+hill, h))
    if scene[0] in ('terminal_vieja_las_flores', 'plaza_mayor', 'vieja_las_flores'):
        flat = plan.PLAZA
        level(grid, h, flat['x'], flat['z'], flat['rx'], flat['rz'], flat['height'], 8)
    return grid, h


def shore_side(water):
    return water > .7  # At the mouths the sea has no bank.


# ---- Everything together.
def rounded(line, digits=1):
    return [[round(float(v), digits) if digits else int(round(float(v))) for v in p] for p in np.asarray(line)]


def borders(coast):
    at = lambda x: float(np.interp(x, coast[:, 0], coast[:, 1]))
    arcs = {}
    for i, (name, points) in enumerate(plan.ARCS.items()):
        points = [(x, at(x) if z is None else z) for x, z in points]
        line = curve(points, 30)
        arcs[name] = line if name.startswith('coast') else wobble(line, 28, 200+i)

    def ring(names):
        out = []
        for n in names:
            if n.startswith('shore'):
                a, b = map(float, n.split(':')[1:])
                piece = np.vstack([[a, at(a)], coast[(coast[:, 0] > a) & (coast[:, 0] < b)], [b, at(b)]])
            else:
                piece = arcs[n[1:]][::-1] if n[0] == '-' else arcs[n]
            if out and not np.allclose(out[-1][-1], piece[0]):
                if len(out) == 1 and np.allclose(out[0][0], piece[0]):
                    out[0] = out[0][::-1]
                elif np.allclose(out[-1][-1], piece[-1]):
                    piece = piece[::-1]
            assert not out or np.allclose(out[-1][-1], piece[0]), (names, n)
            out.append(piece)
        assert np.allclose(out[-1][-1], out[0][0]), names
        return np.vstack([p[:-1] for p in out]+[out[0][:1]])
    return [(d, ring(d[6]), [ring(d[7])] if d[7] else []) for d in plan.DISTRICTS], {p[0]: arcs[p[6]] for p in plan.SECTORS}, [(arcs[n], wide) for n, wide in plan.BELTS]


def part_of(line, districts, sectors, k):
    """Which of plan.PARTS every point of a road is in, as a number. It only ever goes up. The open land has no border of its own."""
    within = lambda ring, p: inside(p[0], p[1], ring)
    begins = {2: districts['southeast'], 4: sectors['afueras'], 5: districts['industrial'], 6: sectors['vieja_las_flores']}
    out = []
    for p in line:
        k = max([k]+[n for n, ring in begins.items() if n > k and within(ring, p)])
        if k == 0 and not within(districts['central'], p) or k == 2 and not within(districts['southeast'], p):
            k += 1
        out.append(k)
    return out


def drive(item, roads, spot, blocks, places, red, districts, sectors):
    """One drive, as a row for every 500 m: where it is, what lies at both sides, and the minutes since the start."""
    id_, name, a, b, ids = item
    roads = {r['id']: r for r in roads}
    line, speed, number, parts = [], [], [], []
    for i in ids:
        part = roads[i]['line']
        k0 = int(np.hypot(*(part[:, :2]-a).T).argmin()) if i == ids[0] else 0
        k1 = int(np.hypot(*(part[:, :2]-b).T).argmin())+1 if i == ids[-1] else len(part)
        part = part[k0:k1]
        line.append(part)
        parts = part_of(part, districts, sectors, parts[-1] if parts else 0)
        number += parts
        speed.append([plan.SPEED[roads[i]['kind'] if k in (1, 3) else 'town'] for k in parts])
    line, speed = np.vstack(line), np.concatenate(speed)
    s = along(line)
    minutes = np.concatenate([[0], np.cumsum(np.diff(s)/1000/speed[1:]*60)])
    points = []
    for d in [*np.arange(0, s[-1], 500), s[-1]]:
        p = np.array([np.interp(d, s, line[:, k]) for k in range(3)])
        i = min(int(np.searchsorted(s, d, side='right')), len(s)-1)
        way = line[i, :2]-line[i-1, :2]
        way /= hypot(*way)+1e-9
        sides = []
        for turn in (1, -1):  # Left is north on the way east.
            q = p[:2]+np.array([way[1], -way[0]])*120*turn
            crop = next((f['crop'] for f in blocks if hypot(f['polygon'][0][0]-q[0], f['polygon'][0][1]-q[1]) < 1800 and inside(*q, f['polygon'])), None)
            kind = spot(*q)['ground']
            sides.append(f'farmland, {crop}' if crop and kind == 'farmland' else kind)
        beside = sorted((round(hypot(t['x']-p[0], t['z']-p[1])), t['id']) for t in places if hypot(t['x']-p[0], t['z']-p[1]) < 700)
        points.append(dict(part=plan.PARTS[number[i]][0], km=round(d/1000, 2), x=round(p[0], 1), z=round(p[1], 1), height=round(p[2], 1), ground=spot(*p[:2])['ground'], left=sides[0], right=sides[1], places=[t for _, t in beside[:4]],
                           viaduct=round(float(np.hypot(*(red[:, :2]-p[:2]).T).min())), speed=int(speed[i]), minutes=round(float(np.interp(d, s, minutes)), 1)))
    cut = [(k, number.index(k), len(number)-1-number[::-1].index(k)) for k in sorted(set(number))]
    summary = [dict(id=plan.PARTS[k][0], name_es=plan.PARTS[k][1], from_km=round(s[a]/1000, 2), to_km=round(s[min(b+1, len(s)-1)]/1000, 2), minutes=round(float(minutes[min(b+1, len(s)-1)]-minutes[a]), 1)) for k, a, b in cut]
    return dict(id=id_, name=name, roads=ids, length=round(float(s[-1])), minutes=round(float(minutes[-1]), 1), parts=summary, points=points)


def main(out):
    (out/'scenes').mkdir(parents=True, exist_ok=True)
    x, z = MAP.mesh()
    coast = wobble(curve(plan.COAST), 30, 5)
    coast = coast[np.argsort(coast[:, 0], kind='stable')]
    lines = rivers(coast)
    shapes, sectors, belts = borders(coast)
    height, solid, shore, inland, island = relief(x, z, coast, lines)
    height = valleys(height, lines)
    for hill in plan.HILLS[1:]:
        height += mound(x, z, hill, 0)*(1+.25*noise(44, 700))*solid

    a, b, run = plan.RUNWAY['a'], plan.RUNWAY['b'], plan.RUNWAY
    level(MAP, height, 0, a[1]+150, 1750, 380, run['height'], 420)
    flat, half = plan.OLD_SCENE, plan.OLD_SCENE['size']/2
    level(MAP, height, flat['x']+half, flat['z']+half, half+60, half+45, flat['height'], 80)
    spots = [(d, p) for d, rows in plan.PLACES.items() for p in rows]+[('south', p) for p in plan.FARMS]
    for _, (id_, px, pz, kind, _, _) in spots:
        if kind not in ('nature', 'transport') and id_ not in plan.ON_WATER:
            part = MAP.box([(px, pz)], 90)
            level(MAP, height, px, pz, 40, 40, float(height[part].mean()), 110)
    height, water = beds(height, lines)
    lakes, lake_masks = [], np.zeros(height.shape, bool)

    for item in plan.LAKES:
        course = lines['rio_de_las_flores' if item['id'] == 'lago_rio_grande' else 'brazo_este'][1]
        flood = lake(height, item, course)
        lake_masks |= flood
        edge = outline(flood)
        shore_ = MAP.mask([edge]) & ~flood & (height < item['level']+20)  # The smooth edge takes a little more land than the flood.
        height[shore_] = np.minimum(height[shore_], item['level']-.5)
        lakes.append(dict(id=item['id'], name=item['name'], dam=item['dam'], level=item['level'], area_km2=round(flood.sum()*STEP**2/1e6, 2),
                          depth=round(float(item['level']-height[flood].min()), 1), wall=dict(points=rounded(item['wall']), crest=item['level']+4), polygon=rounded(edge+edge[:1])))

    height, roads, bridges = build_roads(height, lines, water | lake_masks)
    # The roads moved the level ground of the old scene a little. It is the stage that fixes the height here.
    level(MAP, height, flat['x']+half, flat['z']+half, half+15, half+10, flat['height'], 20)
    for r in roads:
        p = r['line']
        off = np.hypot(*(np.maximum(0, abs(p[:, :2]-(flat['x']+half, flat['z']+half))-half-15)).T)
        p[:, 2] += (flat['height']-p[:, 2])*(1-smooth(off, 0, 30))
    pad = plan.PLAZA
    level(MAP, height, pad['x'], pad['z'], pad['rx'], pad['rz'], pad['height'], 15)
    for r in roads:
        p = r['line']
        off = np.hypot(np.maximum(0, abs(p[:, 0]-pad['x'])-pad['rx']), np.maximum(0, abs(p[:, 1]-pad['z'])-pad['rz']))
        p[:, 2] += (pad['height']-p[:, 2])*(1-smooth(off, 0, 12))
    height += mound(x, z, plan.OLD_HILL)*(z < flat['z']-10)  # Last, because the valley and the streets would flatten it.
    height, _ = beds(height, lines)
    height = np.where((shore > 0) & ~water, np.maximum(height, .4), height)
    Image.fromarray(np.rint((height-LOWEST)/UNIT).clip(0, 65535).astype('u2')).save(out/'height.png', compress_level=8)
    height = (np.rint((height-LOWEST)/UNIT)*UNIT+LOWEST).astype('f4')  # From here on, the heights that the file has.

    zones = {d[0]: MAP.mask([ring], holes) for d, ring, holes in shapes}
    isle = curve(plan.ISLAND+plan.ISLAND[:1])
    parts = {n: MAP.mask([ring]) for n, ring in sectors.items()}
    ground, slope = cover(height, x, z, shore, inland, island, water, lake_masks, lines, zones, parts, belts, roads)
    picture = Image.fromarray(ground, 'P')
    picture.putpalette([v for name in GROUND for v in draw.COLOURS[name]])
    picture.save(out/'ground.png', optimize=True)
    blocks, canals, trees = fields(ground, roads, parts['vieja_las_flores'], lines)
    animals = livestock(ground, roads, parts['llanos'])

    def spot(px, pz):
        col, row = (int(np.clip(round(float(v)), 0, n-1)) for v, n in zip(MAP.pixel(px, pz), (MAP.nx, MAP.nz)))
        return dict(height=round(float(MAP.sample(height, np.array([[px, pz]]))[0]), 1), ground=GROUND[ground[row, col]], slope_percent=round(float(slope[row, col])*100, 1))


    districts = []
    for (id_, name, title, lore, what, high, _, _), ring, holes in shapes:
        polygons = [ring]+([isle] if id_ == 'pacific' else [])
        districts.append(dict(id=id_, name=name, name_es=title, what=what, area_km2=round((sum(map(area, polygons))-sum(map(area, holes)))/1e6, 2), lore_km2=lore, lore_height=list(high),
                              polygons=[rounded(p) for p in polygons], holes=[rounded(p) for p in holes]))

    rings = sectors
    sectors = [dict(id=i, name=n, name_es=e, district=d, what=w, area_km2=round(area(rings[i])/1e6, 2), lore_km2=lore, polygon=rounded(rings[i])) for i, n, e, d, w, lore, _ in plan.SECTORS]

    places = []
    for district, (id_, px, pz, kind, front, title) in spots:
        places.append(dict(id=id_, name=plan.LORE_NAMES.get(id_, title), name_es=title, district=district, kind=kind, x=px, z=pz, **spot(px, pz), front=front))
        if (id_, px) in [f[:2] for f in plan.FARMS]:
            places[-1]['invented'] = True

    streams = []
    for id_, (title, line, into) in lines.items():
        bed = MAP.sample(height, line)
        # The water is as high as the finished bed needs, and never rises on the way down.
        level_ = np.maximum.accumulate(np.maximum(line[:, 2], bed+.4)[::-1])[::-1]
        for item in plan.LAKES:
            if (item['id'] == 'lago_rio_grande') == (id_ == 'rio_de_las_flores') and id_ in ('rio_de_las_flores', 'brazo_este'):
                dam = int(np.hypot(*(line[:, :2]-np.mean(item['wall'], 0)).T).argmin())
                level_[:dam] = np.maximum(level_[:dam], item['level'])
        wide = stones(line) if not id_.startswith('delta') else line[:, 3]
        streams.append(dict(id=id_, name=title, into=into, columns=['x', 'z', 'water', 'width', 'bed', 'stones'], points=rounded(np.column_stack([line[:, :2], level_, line[:, 3], bed, wide]), 2)))

    def track(points):
        line = even(curve(points), 40)
        return np.column_stack([line, MAP.sample(height, line)])
    shore_line = coast[(coast[:, 0] >= MAP.x0) & (coast[:, 0] <= plan.FRAME['x1'])]
    shore_line = np.vstack([[MAP.x0, np.interp(MAP.x0, *coast.T)], shore_line, [plan.FRAME['x1'], np.interp(plan.FRAME['x1'], *coast.T)]])
    beaches = [dict(name=n, line=rounded(coast[(coast[:, 0] > lo) & (coast[:, 0] < hi)])) for n, lo, hi in plan.BEACHES]
    trail = np.vstack([route(height, water, p, q, .3)[(i > 0):] for i, (p, q) in enumerate(zip(plan.TRAIL, plan.TRAIL[1:]))])

    metro = []
    for id_, name, colour, points, stops in plan.METRO:
        line = track(points)
        s = along(line)
        rows, minutes = [], 0
        for name_s, sx, sz, *new in stops:
            k = int(np.hypot(*(line[:, :2]-(sx, sz)).T).argmin())
            if rows:
                piece = slice(min(k, last), max(k, last)+1)
                out_of_town = (line[piece, 0] > plan.TRAIN['open_from']) & (line[piece, 0] < plan.TRAIN['open_to'])
                fast = np.where(out_of_town, plan.TRAIN['open'], plan.TRAIN['town'])
                minutes += float((np.diff(s[piece])/1000/fast[1:]*60).sum())+plan.TRAIN['stop']
            last = k
            rows.append(dict(name=name_s, x=sx, z=sz, **spot(sx, sz), minutes=round(minutes, 1), **({'invented': True} if new else {})))
        over = {'viaduct': dict(start=[plan.TRAIN['open_from'], round(float(line[np.hypot(line[:, 0]-plan.TRAIN['open_from'], (line[:, 1]+5600)/9).argmin(), 1]), 1)], end=list(points[-1]), note='From start to end the line runs on a viaduct.')} if id_ == 'linea_1_roja' else {}
        metro.append(dict(id=id_, name=name, colour=colour, columns=['x', 'z', 'ground'], points=rounded(line), stations=rows, **over))

    patches = []
    wet = {r['id']: r['points'] for r in streams}
    for item in plan.SCENES:
        grid, h = patch(item, height, ground, wet, roads)
        lowest = int(np.floor(h.min()))-1
        Image.fromarray(np.rint((h-lowest)/.02).clip(0, 65535).astype('u2')).save(out/'scenes'/f'{item[0]}.png', optimize=True)
        middle = float(h[grid.nz//2, grid.nx//2])
        patches.append((round(middle, 1), dict(file=f'scenes/{item[0]}.png', x0=grid.x0, z0=grid.z0, step=grid.step, columns=grid.nx, rows=grid.nz, lowest=lowest, unit=.02)))
    for old_file in (out/'scenes').glob('*.png'):
        if old_file.stem not in [s[0] for s in plan.SCENES]:
            old_file.unlink()

    data = dict(
        title='Las Flores Ciudad Libre, 2077', units='metres', axes='x to the east, y up, z to the south. x = 0 is the central axis and z = 0 the coast at the port.', frame=plan.FRAME,
        height=dict(file='height.png', step=STEP, lowest=LOWEST, unit=UNIT, note=f'height = {LOWEST} + grey * {UNIT}. The centre of the first pixel is at x0 + {STEP/2:g}, z0 + {STEP/2:g}. Beds of rivers and lakes are ground, not water.'),
        ground=dict(file='ground.png', step=STEP, kinds=GROUND),
        districts=districts, sectors=sectors, places=places, rivers=streams, lakes=lakes, coast=rounded(shore_line), islands=[dict(id='isla_de_oro', name='Isla de Oro', area_km2=round(area(isle)/1e6, 2), polygon=rounded(isle))],
        beaches=beaches, peaks=[dict(name=n, x=px, z=pz, **spot(px, pz)) for n, px, pz, _ in plan.PEAKS], hills=[dict(name=n, x=hx, z=hz, **spot(hx, hz)) for n, hx, hz, *_ in plan.HILLS+[plan.OLD_HILL]],
        port=dict(piers=[dict(id=i, name=n, a=list(p), b=list(q), width=w, water_depth=round(-float(MAP.sample(height, np.array([[q[0], q[1]+40]], float))[0]), 1)) for i, n, p, q, w in plan.PIERS]),
        runway={**plan.RUNWAY, 'a': list(a), 'b': list(b), 'length': b[0]-a[0]},
        roads=[dict(id=r['id'], name=r['name'], kind=r['kind'], width=r['width'], closed=r['closed'], columns=['x', 'z', 'y'], points=rounded(r['line'])) for r in roads],
        bridges=bridges, trails=[dict(id='sendero_del_puma', name='Sendero del Puma', points=rounded(np.column_stack([trail, MAP.sample(height, trail)])))],
        metro=metro, train=plan.TRAIN, speed=plan.SPEED,
        rail=[dict(id=i, name=n, columns=['x', 'z', 'ground'], points=rounded(track(p)), stations=[dict(name=s, x=sx, z=sz, **spot(sx, sz)) for s, sx, sz in stops]) for i, n, p, stops in plan.RAIL],
        ferries=[dict(id=plan.FERRY[0], name=plan.FERRY[1], points=rounded(curve(plan.FERRY[2], 60)))],
        scenes=[dict(id=i, name=n, place=p, origin=list(o), size=list(s), height=high, ground=g, why=w, terrain=fine) for (i, n, p, o, s, g, w), (high, fine) in zip(plan.SCENES, patches)],
        drives=[drive(d, roads, spot, blocks, places, np.array(metro[0]['points']), {d['id']: d['polygons'][0] for d in districts}, rings) for d in plan.DRIVES],
        zones=[dict(name=n, low=a_, high=b_, ground=g, plants=p) for n, a_, b_, g, p in plan.ZONES],
        crops={k: dict(name_es=n, colour=c) for k, (n, c, *_) in plan.CROPS.items()}, fields=blocks, canals=canals, tree_rows=trees, streets=streets(ground, zones | parts, roads), **animals, livestock=[dict(id=i, name=n) for i, n, _, _ in plan.LIVESTOCK], houses=lone_houses(ground, roads),
        green_belts=[dict(border=n, width=2*w, points=rounded(line)) for (n, w), (line, _) in zip(plan.BELTS, belts)])
    for s in data['scenes']:
        s.update({'kit': kit for kit, ids in plan.KITS.items() if s['id'] in ids})
    data['scenes'][0].update(station='Terminal Vieja Las Flores', market=[plan.OLD_SCENE['x']+66, plan.OLD_SCENE['z']+93], stage='target/usd_city_stage', note='Scene (sx, sy, sz) is map (x + sx, height + sy, z + sz). Nothing is turned.')
    next(s for s in data['scenes'] if s['id'] == 'plaza_mayor').update(stage='target/plaza_stage', note='The stage has the axes of terminal_vieja_las_flores: stage (sx, sy, sz) is map (22507 + sx, 33 + sy, -7510 + sz). Nothing is turned.')
    rows = [f'{json.dumps(k)}: '+('[\n  '+',\n  '.join(json.dumps(v, ensure_ascii=False) for v in value)+'\n]' if isinstance(value, list) and value and isinstance(value[0], dict) else json.dumps(value, ensure_ascii=False)) for k, value in data.items()]
    (out/'map.json').write_text('{\n'+',\n'.join(rows)+'\n}\n')
    draw.main(out)


if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else HERE)
