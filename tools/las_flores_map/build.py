"""Make the map of Las Flores from plan.py: height.png, ground.png, map.json and map.png.

From the repository root:
    target/venv/bin/python tools/las_flores_map/build.py [folder]

The order matters: coast and relief, hills, valleys of the rivers, level ground, lakes, roads that cut and fill, and the river beds
again. map.json is written last, from the finished terrain, and draw.py makes the picture from the written files only.
"""
import json
from math import hypot
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import distance_transform_edt, gaussian_filter, gaussian_filter1d, label, map_coordinates
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra

import draw
import plan

HERE = Path(__file__).parent
STEP = plan.STEP
X0, Z0 = plan.FRAME['x0'], plan.FRAME['z0']
NX, NZ = (plan.FRAME['x1']-X0)//STEP, (plan.FRAME['z1']-Z0)//STEP
LOWEST, UNIT = -100, .05  # Height of grey 0, and metres for one grey.
GROUND = ['ocean', 'beach', 'river', 'swamp', 'forest', 'farmland', 'scrub', 'desert', 'rock', 'snow', 'urban']
NAMES = dict(zip(GROUND, range(len(GROUND))))


# ---- Small tools.
def smooth(a, lo, hi):
    t = np.clip((a-lo)/(hi-lo), 0, 1)
    return t*t*(3-2*t)


def noise(seed, size):
    """Smooth noise between about -1 and 1 over the whole map. `size` is the metres between two random values."""
    rng = np.random.default_rng(seed)
    n = (NZ*STEP//size+4, NX*STEP//size+4)
    k = size/STEP
    rows, cols = np.arange(NZ)/k+1, np.arange(NX)/k+1
    small = rng.uniform(-1, 1, n)
    if k > 8:  # Coarse noise is made small and enlarged, which is much faster.
        q = 4
        part = map_coordinates(small, np.meshgrid(np.arange(NZ//q+2)*q/k+1, np.arange(NX//q+2)*q/k+1, indexing='ij'), order=3, mode='nearest')
        return map_coordinates(part, np.meshgrid(np.arange(NZ)/q, np.arange(NX)/q, indexing='ij'), order=1).astype('f4')*1.5
    return map_coordinates(small, np.meshgrid(rows, cols, indexing='ij'), order=1).astype('f4')*1.2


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


def pixel(x, z):
    return (np.asarray(x)-X0)/STEP-.5, (np.asarray(z)-Z0)/STEP-.5


def sample(h, line):
    col, row = pixel(line[:, 0], line[:, 1])
    return map_coordinates(h, [row, col], order=1, mode='nearest')


def mask(polygons, holes=()):
    image = Image.new('1', (NX, NZ))
    pen = ImageDraw.Draw(image)
    for shapes, value in ((polygons, 1), (holes, 0)):
        for p in shapes:
            pen.polygon([tuple(c) for c in np.stack(pixel(*np.array(p)[:, :2].T), 1)], fill=value)
    return np.array(image)


def area(p):
    x, z = np.array(p)[:, :2].T
    return abs(np.dot(x, np.roll(z, 1))-np.dot(z, np.roll(x, 1)))/2


def near(line, window=None):
    """For every pixel the distance in metres to a line, and which of its points is the nearest."""
    a, b, c, d = window or (0, NZ, 0, NX)
    s = along(line)
    t = np.arange(0, s[-1], STEP*.6)
    col, row = pixel(np.interp(t, s, line[:, 0]), np.interp(t, s, line[:, 1]))
    col, row = np.rint(col).astype(int)-c, np.rint(row).astype(int)-a
    ok = (col >= 0) & (col < d-c) & (row >= 0) & (row < b-a)
    which = np.zeros((b-a, d-c), int)
    which[row[ok], col[ok]] = np.searchsorted(s, t[ok], side='right')
    far, (i, j) = distance_transform_edt(which == 0, return_indices=True)
    return (far*STEP).astype('f4'), np.maximum(0, which[i, j]-1)


def crossings(a, b):
    """Where line a crosses line b: (index in a, x, z, sine of the angle, index in b)."""
    out = []
    p, r = a[:-1, :2], np.diff(a[:, :2], axis=0)
    for j in range(len(b)-1):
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
    main = wobble(curve(plan.RIVER), 45, 11)
    east = wobble(curve(plan.EAST), 40, 12)
    end = int(np.hypot(*(main[:, :2]-(3560, -3980)).T).argmin())  # Where the east branch comes in.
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


def relief(x, z, coast):
    """Heights before water and people: coast, plain, desert, foothills and mountains."""
    inland = np.interp(x[0], coast[:, 0], coast[:, 1])[None, :]-z
    land = inland > 0
    island = mask([curve(plan.ISLAND+plan.ISLAND[:1])])
    solid = land | island
    shore = (distance_transform_edt(solid)-distance_transform_edt(~solid)).astype('f4')*STEP
    far = np.clip(inland, 0, 22500)
    base = PchipInterpolator(*np.array(plan.PROFILE, float).T)(far)
    low = PchipInterpolator([0, 300, 2000, 6000, 9000, 10000, 11500, 12500, 14000, 22500], [1.5, 3.5, 6, 9, 13, 22, 60, 150, 460, 460])(far)
    base = np.where(inland < 14000, base+(low-base)*(1-smooth(x, -8300, -6500)), base)
    dry = smooth(x, 5300, 8900)
    base = base+dry*122*smooth(inland, 60, 1500)*(1-smooth(inland, 11500, 15000))
    size = np.interp(base, [0, 20, 40, 100, 400, 1000, 2000, 3000], [.5, 1.2, 3, 16, 80, 210, 320, 360])+dry*9*smooth(inland, 300, 1500)
    rough = sum(a*(1-2*np.abs(noise(20+i, s))) for i, (s, a) in enumerate(((3200, .42), (1500, .34), (720, .2), (340, .075), (160, .025), (80, .01))))
    soft = .6*noise(40, 1300)+.3*noise(41, 500)+.1*noise(42, 200)
    steep = smooth(base, 60, 400)
    height = base+size*(rough*steep+soft*(1-steep))
    for a, b, high in plan.CLIFFS:
        edge = smooth(x, a, a+700)*(1-smooth(x, b-500, b))
        height = np.maximum(height, edge*high*smooth(shore, 15, 130)*(1-smooth(shore, 250, 1500))*(1+.25*soft))
    for _, hx, hz, rx, rz, high in plan.HILLS:
        height = height+high*(1-smooth(np.hypot((x-hx)/rx, (z-hz)/rz), .15, 1.05))
    for _, px, pz, high in plan.PEAKS:
        height = height+high*np.exp(-np.hypot(x-px, z-pz)/300)*(1+.15*noise(50, 240))
    only_island = island & (inland < 0)
    height = np.where(height > 2500, 2500+480*np.tanh((height-2500)/480), height)
    dune = 1.2+4*smooth(shore, 0, 200)
    for _, hx, hz, rx, rz, high in plan.HILLS[1:2]:
        dune = dune+high*(1-smooth(np.hypot((x-hx)/rx, (z-hz)/rz), 0, 1))*(1+.15*soft)
    height = np.where(only_island, dune, height)
    height = np.where(solid, np.maximum(height*smooth(shore, -40, 60), .6), 0)
    deepest = inland.min(0, keepdims=True)
    sea = -60*np.clip(np.minimum(-shore/900, inland/deepest), 0, 1)**.72-.6
    height = np.where(solid, height, np.maximum(sea*(1+.06*soft), -75))
    a, b, c, e, deep = plan.BASIN
    basin = smooth(x, a-120, a)*(1-smooth(x, c, c+120))*smooth(z, b-60, b)*(1-smooth(z, e, e+200))
    return np.where(solid, height, np.minimum(height, height+(deep-height)*basin)).astype('f4'), solid, shore


def valleys(height, lines):
    """Blend the land into the valleys. Near a stream the land is a little above the water, and the bed lies below it."""
    for _, line, _ in reversed(list(lines.values())):
        far, k = near(line)
        water, width = line[k, 2], line[k, 3]
        off = np.maximum(0, far-width/2)
        bank = water+np.interp(water, [0, 2, 8], [.6, 1.6, 2.6])+off*np.interp(water, [0, 15, 60, 300, 900], [.002, .006, .015, .1, .4])
        reach = np.interp(water, [0, 15, 60, 300, 900], [260, 330, 420, 800, 1000])
        bank, weight = gaussian_filter(bank, 7), gaussian_filter(1-smooth(off, 25, reach), 3)
        height = np.where(height > -.3, height*(1-weight)+bank*weight, height)
    return height


def beds(height, lines):
    wet = np.zeros(height.shape, bool)
    for name, (_, line, _) in lines.items():
        far, k = near(line)
        water, width = line[k, 2], line[k, 3]
        inside = far < np.maximum(width/2, STEP*1.6)
        height = np.where(inside, np.minimum(height, water-(5.2 if name.startswith('delta') else depth(width))), height)
        wet |= inside
    return height.astype('f4'), wet


def level(height, x, z, rx, rz, high, soft):
    """Make a rectangle of ground level, with a soft edge."""
    gx, gz = GRID
    off = np.hypot(np.maximum(0, abs(gx-x)-rx), np.maximum(0, abs(gz-z)-rz))
    w = 1-smooth(off, 0, soft)
    return height*(1-w)+high*w


def lake(height, item, line):
    """Flood the valley behind a dam up to its level. Returns the water as a mask."""
    barrier = near(np.array([p for p in item['wall']], float))[0] < STEP*1.2
    dam = np.array(item['wall'], float).mean(0)
    up = line[:int(np.hypot(*(line[:, :2]-dam).T).argmin())]
    up = up[along(up) < along(up)[-1]-60]
    parts, _ = label((height < item['level']) & ~barrier)
    col, row = np.rint(pixel(*up[-1, :2])).astype(int)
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
    p = np.stack([gaussian_filter(p[:, k], 2.5, mode='wrap') for k in (1, 0)], 1)[::4]
    return [((c-1)*STEP+X0, (r-1)*STEP+Z0) for c, r in p]


# ---- Roads.
def route(height, close, a, b, most):
    """The cheapest way from a to b over the hills. Steep steps and the land `close` to water cost a lot."""
    cell = 80 if most > .12 else 40  # Wider bends in the mountains, so that the road does not undercut itself.
    k = cell//STEP
    r = 900+.25*hypot(b[0]-a[0], b[1]-a[1])
    lo = np.maximum(0, [(min(a[1], b[1])-r-Z0)//cell, (min(a[0], b[0])-r-X0)//cell]).astype(int)
    hi = np.minimum([NZ//k, NX//k], [(max(a[1], b[1])+r-Z0)//cell, (max(a[0], b[0])+r-X0)//cell]).astype(int)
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
    node = lambda p: number[int((p[1]-Z0)//cell-lo[0]), int((p[0]-X0)//cell-lo[1])]
    _, back = dijkstra(graph, indices=node(a), return_predecessors=True)
    way = [node(b)]
    while way[-1] != node(a):
        way.append(back[way[-1]])
    way = np.array(way[::-1])
    line = np.stack([(way % shape[1]+lo[1]+.5)*cell+X0, (way//shape[1]+lo[0]+.5)*cell+Z0], 1)[1:-1]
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


def build_roads(height, lines, water, mountain):
    roads, bridges, tunnels = [], [], []
    close = distance_transform_edt(~water) < 7
    for name, title, kind, free, points in plan.ROADS:
        width, most = plan.CLASSES[kind]
        if free:
            line, busy = np.array(points[:1], float), close | (~mountain & (GRID[0] > 4200) if name == 'camino_de_la_vina' else False)  # Its east end stays in Los Andes.
            for a, b in zip(points, points[1:]):
                leg = route(height, busy, a, b, most)
                line = np.vstack([line, leg[1:]])
                col, row = np.rint(pixel(*leg.T)).astype(int)
                for i, j in np.ndindex(7, 7):  # The next leg keeps away from this one.
                    busy[np.clip(row+i-3, 0, NZ-1), np.clip(col+j-3, 0, NX-1)] = True
        else:
            line = curve(points)
        line = even(line)
        s = along(line)
        y = sample(height, line)
        skip = np.zeros(len(line), bool)
        decks = []
        for stream, (_, course, _) in lines.items():
            for i, x, z, sine, j in crossings(line, course):
                half = course[j, 3]/2/max(sine, .35)+25
                deck = course[j, 2]+5
                here = abs(s-s[i]) <= half+STEP
                skip |= here
                decks.append((s[i], half, deck))
                title_b = plan.BRIDGE_NAMES.get((name, stream), f'Puente de {title}')
                bridges.append(dict(id=f'puente_{len(bridges)+1}', name=title_b, road=name, river=stream, x=round(x, 1), z=round(z, 1), length=round(2*half), water=round(course[j, 2], 1)))
        for id_, title_t, road, x, a, b in plan.TUNNELS:
            if road == name:
                inside = (line[:, 1] > a-30) & (line[:, 1] < b+10)
                skip |= inside
                tunnels.append(dict(id=id_, name=title_t, road=road, points=[[x, a], [x, b]], length=abs(b-a)))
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
        # Cut and fill, but leave the water, the bridges and the hill over a tunnel as they are.
        c, r = pixel(line[:, 0], line[:, 1])
        window = (max(0, int(r.min())-14), min(NZ, int(r.max())+15), max(0, int(c.min())-14), min(NX, int(c.max())+15))
        part = np.s_[window[0]:window[1], window[2]:window[3]]
        far, k = near(line, window)
        w = (1-smooth(far, width/2+6, width/2+(45 if kind == 'mountain' else 75)))*~skip[np.minimum(k, len(skip)-1)]*~water[part]
        height[part] = height[part]*(1-w)+y[k]*w
    # Later roads move the ground of earlier ones a little, so read the ground again.
    for r in roads:
        line, skip = r['line'], r['skip']
        ground = gaussian_filter(sample(height, line), 1.5, mode='nearest')
        keep = ~skip & (abs(ground-line[:, 2]) < (10 if r['kind'] == 'mountain' else 2.5))
        line[keep, 2] = .5*line[keep, 2]+.5*ground[keep]
    return height, roads, bridges, tunnels


# ---- Ground.
def cover(height, x, z, shore, water, lakes, lines, zones):
    """What covers the ground. Every border between two kinds is torn by the same noise, so one thins out into the other."""
    t = .45*noise(60, 1100)+.3*noise(61, 380)+.25*noise(62, 130)+.3*noise(65, 45)
    t2 = .5*noise(63, 800)+.35*noise(64, 240)+.2*noise(66, 50)
    gz, gx = np.gradient(gaussian_filter(height, 1), STEP)
    slope = np.hypot(gx, gz)
    g = np.full(height.shape, NAMES['scrub'], 'u1')
    wood = np.interp(x, [-12000, -7000, -3500, 1500, 5500, 7500], [1.5, 1.15, .5, .22, -.2, -1])+.55*smooth(height, 60, 350)*(1-smooth(height, 1700, 2300))*(1-smooth(x, 3500, 8000))
    g[wood+.6*t > .62] = NAMES['forest']
    sand = np.interp(x, [4800, 7000, 9500], [-.5, .42, 1.5])-1.2*smooth(height, 500, 1500)
    g[sand+.5*t > .5] = NAMES['desert']
    wet_wood = np.interp(x, [-11000, -9300, -7000, -5000], [.25, .42, -.25, -2])-(height-9)/14-1.1*(1-smooth(-z, 1100, 2500))+.5*(1-smooth(np.hypot(x+10050, z+2750), 300, 900))
    g[(wet_wood+.75*t2 > .25) & (height < 24) & (shore > 250)] = NAMES['swamp']
    far = near(lines['rio_de_las_flores'][1])[0]
    east = near(lines['brazo_este'][1])[0]
    field = np.minimum(1, 1.15-far/2300)*smooth(z, -11600, -9800)*smooth(x, 2200, 2700)*(1-smooth(height, 55, 110))
    g[(field+.25*t2 > .42) & (x > 2450) & (z < -2400)] = NAMES['farmland']
    g[(east < 170+120*t2) & (height < 420) & (x > 5000)] = NAMES['scrub']
    g[(east < 90+60*t) & (height < 260) & (x > 5000)] = NAMES['farmland']
    g[(height > 2000+300*t) | ((slope > .62) & (height > 250))] = NAMES['rock']
    g[(x > 6000) & (slope > .42)] = NAMES['rock']
    dam = plan.LAKES[0]['wall']
    g[(np.hypot(x-np.mean(dam, 0)[0], z-np.mean(dam, 0)[1]) < 520*(1+.4*t)) & (slope > .2)] = NAMES['rock']
    g[height > 2560+260*t2] = NAMES['snow']
    g[zones['south'] & (far < 950+700*t2) & (z > plan.OLD_TOWN_NORTH) & (x < 5300)] = NAMES['urban']
    share = dict(city=1.15, central=.95, north=-.22, northeast=.12, industrial=.85, port=.8, southeast=-.45, pacific=.05, south=-9, los_andes=-9, far_south=-9)
    for name, inside in zones.items():
        g[inside & (t2 < share.get(name, 9)) & (height < 400)] = NAMES['urban']
    for places in plan.PLACES.values():
        for id_, px, pz, kind, _, _ in places:
            size = dict(neighbourhood=330, industry=190, leisure=130, education=260, transport=120, commerce=160).get(kind, 0)
            if id_ in ('linea_1_roja', 'rio_de_las_flores') or not size:
                continue
            g[np.hypot(x-px, z-pz) < size*(1+.35*t)] = NAMES['urban']
    a, b = plan.RUNWAY['a'], plan.RUNWAY['b']
    off = np.hypot(np.maximum(0, abs(x-(a[0]+b[0])/2)-(b[0]-a[0])/2), np.maximum(0, abs(z-a[1])-40))
    g[off < 190+230*t2+90*t] = NAMES['scrub']
    g[off < 60] = NAMES['scrub']
    for id_ in ('parque_de_las_montanas', 'sierra_verde_park'):
        px, pz = next((p[1], p[2]) for q in plan.PLACES.values() for p in q if p[0] == id_)
        g[np.hypot((x-px)/1.5, z-pz) < 270*(1+.4*t)] = NAMES['forest']
    for _, lo, hi in plan.BEACHES:
        g[(shore > 0) & (shore < 85+25*t2) & (x > lo) & (x < hi) & (z < 1300)] = NAMES['beach']
    g[(shore > 0) & (shore < 45) & (z > 1300)] = NAMES['beach']
    g[water | lakes] = NAMES['river']
    g[shore < 0] = NAMES['ocean']
    return g, slope


# ---- Everything together.
def rounded(line, digits=1):
    return [[round(float(v), digits) for v in p] for p in np.asarray(line)]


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
    return [(d, ring(d[6]), [ring(d[7])] if d[7] else []) for d in plan.DISTRICTS]


def old_town(south):
    """The part of the South District south of a line: both parts share that border."""
    p = np.array(south)
    keep = p[p[:, 1] >= plan.OLD_TOWN_NORTH]
    cut = next(i for i in range(len(keep)) if hypot(*(keep[i]-keep[i-1])) > 400)
    return np.vstack([keep[cut:], keep[:cut], keep[cut:cut+1]])


def main(out):
    global GRID
    out.mkdir(parents=True, exist_ok=True)
    x, z = np.meshgrid(X0+(np.arange(NX)+.5)*STEP, Z0+(np.arange(NZ)+.5)*STEP)
    GRID = x, z = x.astype('f4'), z.astype('f4')
    coast = wobble(curve(plan.COAST), 14, 5)
    coast = coast[np.argsort(coast[:, 0], kind='stable')]
    lines = rivers(coast)
    shapes = borders(coast)
    height, solid, shore = relief(x, z, coast)
    height = valleys(height, lines)

    a, b, run = plan.RUNWAY['a'], plan.RUNWAY['b'], plan.RUNWAY
    height = level(height, 0, a[1]+150, 1750, 380, run['height'], 420)
    flat, half = plan.OLD_SCENE, plan.OLD_SCENE['size']/2
    height = level(height, flat['x']+half, flat['z']+half, half+60, half+45, flat['height'], 60)
    for places in plan.PLACES.values():
        for id_, px, pz, kind, _, _ in places:
            if kind not in ('nature', 'transport') and id_ not in plan.ON_WATER:
                high = float(sample(gaussian_filter(height[window(px, pz)], 4), np.array([[px, pz]])-corner(px, pz))[0])
                height = level(height, px, pz, 40, 40, high, 110)
    height, water = beds(height, lines)
    lakes, lake_masks = [], np.zeros(height.shape, bool)
    for item in plan.LAKES:
        course = lines['rio_de_las_flores' if item['id'] == 'lago_rio_grande' else 'brazo_este'][1]
        flood = lake(height, item, course)
        lake_masks |= flood
        edge = outline(flood)
        lakes.append(dict(id=item['id'], name=item['name'], dam=item['dam'], level=item['level'], area_km2=round(flood.sum()*STEP**2/1e6, 2),
                          depth=round(float(item['level']-height[flood].min()), 1), wall=dict(points=rounded(item['wall']), crest=item['level']+4), polygon=rounded(edge+edge[:1])))
    height, roads, bridges, tunnels = build_roads(height, lines, water | lake_masks, next(mask([ring]) for d, ring, _ in shapes if d[0] == 'los_andes'))
    # The roads moved the level ground of the old scene a little. It is the stage that fixes the height here.
    height = level(height, flat['x']+half, flat['z']+half, half+5, half+5, flat['height'], 20)
    for r in roads:
        p = r['line']
        off = np.hypot(*(np.maximum(0, abs(p[:, :2]-(flat['x']+half, flat['z']+half))-half-5)).T)
        p[:, 2] += (flat['height']-p[:, 2])*(1-smooth(off, 0, 20))
    _, hx, hz, rx, rz, high = plan.OLD_HILL  # Last, because the valley and the streets would flatten it.
    height = height+high*(1-smooth(np.hypot((x-hx)/rx, (z-hz)/rz), .15, 1.05))
    height, _ = beds(height, lines)
    height = np.where((shore > 0) & ~water, np.maximum(height, .4), height)
    Image.fromarray(np.rint((height-LOWEST)/UNIT).clip(0, 65535).astype('u2')).save(out/'height.png', optimize=True)
    height = (np.rint((height-LOWEST)/UNIT)*UNIT+LOWEST).astype('f4')  # From here on, the heights that the file has.

    zones = {d[0]: mask([ring], holes) for d, ring, holes in shapes}
    isle = curve(plan.ISLAND+plan.ISLAND[:1])
    ground, slope = cover(height, x, z, shore, water, lake_masks, lines, zones)
    picture = Image.fromarray(ground, 'P')
    picture.putpalette([v for name in GROUND for v in draw.COLOURS[name]])
    picture.save(out/'ground.png', optimize=True)

    def spot(px, pz):
        col, row = (int(round(float(v))) for v in pixel(px, pz))
        return dict(height=round(float(sample(height, np.array([[px, pz]]))[0]), 1), ground=GROUND[ground[row, col]], slope_percent=round(float(slope[row, col])*100, 1))

    districts = []
    for (id_, name, title, lore, what, high, _, _), ring, holes in shapes:
        polygons = [ring]+([isle] if id_ == 'pacific' else [])
        districts.append(dict(id=id_, name=name, name_es=title, what=what, area_km2=round((sum(map(area, polygons))-sum(map(area, holes)))/1e6, 2), lore_km2=lore, lore_height=list(high),
                              polygons=[rounded(p) for p in polygons], holes=[rounded(p) for p in holes]))
    south = next(ring for d, ring, _ in shapes if d[0] == 'south')
    old = old_town(south)
    sectors = [dict(id='vieja_las_flores', name='Old Las Flores', name_es='Vieja Las Flores', district='south', area_km2=round(area(old)/1e6, 2), lore_km2=10, polygon=rounded(old))]

    places = []
    for district, rows in plan.PLACES.items():
        for id_, px, pz, kind, front, title in rows:
            places.append(dict(id=id_, name=plan.LORE_NAMES.get(id_, title), name_es=title, district=district, kind=kind, x=px, z=pz, **spot(px, pz), front=front))
    streams = []
    for id_, (title, line, into) in lines.items():
        bed = sample(height, line)
        # The water is as high as the finished bed needs, and never rises on the way down.
        level_ = np.maximum.accumulate(np.maximum(line[:, 2], bed+.4)[::-1])[::-1]
        for item in plan.LAKES:
            if (item['id'] == 'lago_rio_grande') == (id_ == 'rio_de_las_flores') and id_ in ('rio_de_las_flores', 'brazo_este'):
                dam = int(np.hypot(*(line[:, :2]-np.mean(item['wall'], 0)).T).argmin())
                level_[:dam] = np.maximum(level_[:dam], item['level'])
        streams.append(dict(id=id_, name=title, into=into, columns=['x', 'z', 'water', 'width', 'bed'], points=rounded(np.column_stack([line[:, :2], level_, line[:, 3], bed]), 2)))

    def track(points):
        line = even(curve(points), 40)
        return np.column_stack([line, sample(height, line)])
    shore_line = coast[(coast[:, 0] >= X0) & (coast[:, 0] <= X0+NX*STEP)]
    shore_line = np.vstack([[X0, np.interp(X0, *coast.T)], shore_line, [-X0, np.interp(-X0, *coast.T)]])
    beaches = [dict(name=n, line=rounded(coast[(coast[:, 0] > lo) & (coast[:, 0] < hi)])) for n, lo, hi in plan.BEACHES]
    trail = np.vstack([route(height, water, p, q, .3)[(i > 0):] for i, (p, q) in enumerate(zip(plan.TRAIL, plan.TRAIL[1:]))])
    data = dict(
        title='Las Flores Ciudad Libre, 2077', units='metres', axes='x to the east, y up, z to the south. x = 0 is the central axis and z = 0 the coast at the port.', frame=plan.FRAME,
        height=dict(file='height.png', step=STEP, lowest=LOWEST, unit=UNIT, note=f'height = {LOWEST} + grey * {UNIT}. The centre of the first pixel is at x0 + {STEP/2:g}, z0 + {STEP/2:g}. Beds of rivers and lakes are ground, not water.'),
        ground=dict(file='ground.png', step=STEP, kinds=GROUND),
        districts=districts, sectors=sectors, places=places, rivers=streams, lakes=lakes, coast=rounded(shore_line), islands=[dict(id='isla_de_oro', name='Isla de Oro', area_km2=round(area(isle)/1e6, 2), polygon=rounded(isle))],
        beaches=beaches, peaks=[dict(name=n, x=px, z=pz, **spot(px, pz)) for n, px, pz, _ in plan.PEAKS], hills=[dict(name=n, x=hx, z=hz, **spot(hx, hz)) for n, hx, hz, *_ in plan.HILLS+[plan.OLD_HILL]],
        port=dict(piers=[dict(id=i, name=n, a=list(p), b=list(q), width=w, water_depth=round(-float(sample(height, np.array([[q[0], q[1]+40]], float))[0]), 1)) for i, n, p, q, w in plan.PIERS]),
        runway={**plan.RUNWAY, 'a': list(a), 'b': list(b), 'length': b[0]-a[0]},
        roads=[dict(id=r['id'], name=r['name'], kind=r['kind'], width=r['width'], closed=r['closed'], columns=['x', 'z', 'y'], points=rounded(r['line'])) for r in roads],
        bridges=bridges, tunnels=tunnels, trails=[dict(id='sendero_del_puma', name='Sendero del Puma', points=rounded(np.column_stack([trail, sample(height, trail)])))],
        metro=[dict(id=i, name=n, colour=c, columns=['x', 'z', 'ground'], points=rounded(track(p)), stations=[dict(name=s, x=sx, z=sz, **spot(sx, sz)) for s, sx, sz in stops]) for i, n, c, p, stops in plan.METRO],
        rail=[dict(id=i, name=n, columns=['x', 'z', 'ground'], points=rounded(track(p)), stations=[dict(name=s, x=sx, z=sz, **spot(sx, sz)) for s, sx, sz in stops]) for i, n, p, stops in plan.RAIL],
        ferries=[dict(id=plan.FERRY[0], name=plan.FERRY[1], points=rounded(curve(plan.FERRY[2], 60)))],
        scenes=[dict(id=i, name=n, place=p, origin=list(o), size=list(s), height=spot(o[0]+s[0]/2, o[1]+s[1]/2)['height'], ground=g, why=w) for i, n, p, o, s, g, w in plan.SCENES])
    for s in data['scenes']:
        s.update({'kit': kit for kit, ids in plan.KITS.items() if s['id'] in ids})
    data['scenes'][0].update(station='Terminal Vieja Las Flores', market=[plan.OLD_SCENE['x']+66, plan.OLD_SCENE['z']+93], stage='target/usd_city_stage', note='Scene (sx, sy, sz) is map (x + sx, height + sy, z + sz). Nothing is turned.')
    rows = [f'{json.dumps(k)}: '+('[\n  '+',\n  '.join(json.dumps(v, ensure_ascii=False) for v in value)+'\n]' if isinstance(value, list) and value and isinstance(value[0], dict) else json.dumps(value, ensure_ascii=False)) for k, value in data.items()]
    (out/'map.json').write_text('{\n'+',\n'.join(rows)+'\n}\n')
    draw.main(out)


def window(px, pz, r=30):
    col, row = np.rint(pixel(px, pz)).astype(int)
    return np.s_[max(0, row-r):row+r, max(0, col-r):col+r]


def corner(px, pz, r=30):
    """How far the corner of `window` is from the corner of the map, in metres."""
    col, row = np.rint(pixel(px, pz)).astype(int)
    return np.array([max(0, col-r)*STEP, max(0, row-r)*STEP])


GRID = None

if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else HERE)
