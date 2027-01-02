"""Put the main square of Vieja Las Flores on the map: everything that stands there, with the real ground, river and roads round it.

From the repository root, after tools/usd_city/assets.py and tools/square_kit/make.py:
    target/venv/bin/python tools/plaza/place.py target/plaza_stage

It writes place.npz and place.json, which stage.py and picture.py read. Stage axes are those of tools/usd_city: x east, y up, z south,
and stage (sx, sy, sz) is map (22507 + sx, 33 + sy, -7510 + sz). The middle of the square is at stage (256, 0, 75).
"""
import importlib.util
import json
from math import atan2, hypot, pi
from pathlib import Path
import sys

import numpy as np
from scipy.spatial import cKDTree

TOOLS = Path(__file__).resolve().parents[1]
ROOT = TOOLS.parent
sys.path[:0] = [str(TOOLS/'square_kit'), str(TOOLS/'usd_city')]
import city as terminal  # noqa: E402
import town  # noqa: E402

spec = importlib.util.spec_from_file_location('map_site', TOOLS/'las_flores_map/site.py')
site = importlib.util.module_from_spec(spec)
spec.loader.exec_module(site)

X0, Z0, H0 = 22507, -7510, 33.
MIDDLE = (256, 75)
NEAR, TOWN = 150, 640  # how far the full pieces go, and the houses
KITS = {'': ROOT/'target/square_kit', 'plant': ROOT/'target/plant_kit', 'city': ROOT/'target/new_city_kit', 'old': ROOT/'target/city_kit_final', 'extra': ROOT/'target/city_kit_final/extras'}


class Place:
    def __init__(self):
        self.map = site.Map()
        self.rows = []  # file, x, y, z, turn, sizes
        self.files = {}

    def ground(self, x, z):
        return self.map.height(np.asarray(x, float)+X0, np.asarray(z, float)+Z0)-H0

    def file(self, name, lod=0, paint=None):
        """The file of a piece with the nearest version that exists."""
        key = (name, lod, paint)
        if key not in self.files:
            kit, _, piece = name.rpartition(':')
            folder = KITS[kit]
            if kit in ('old', 'extra'):
                piece = next(p.stem for p in folder.glob('*.glb') if '-lod' not in p.stem and p.stem.split('-', 1)[1] == piece)
                if paint and paint != 'turquoise' and lod == 0 and (folder/paint/f'{piece}.glb').exists():
                    folder = folder/paint
            tries = [f'{piece}-lod{k}' for k in range(lod, 0, -1)]+[piece]
            self.files[key] = str(next(folder/f'{t}.glb' for t in tries if (folder/f'{t}.glb').exists()).relative_to(ROOT))
        return self.files[key]

    def add(self, file, x, y, z, turn=0., size=(1, 1, 1)):
        self.rows.append((file, float(x), float(y), float(z), float(turn), *map(float, size)))


def old_terminal(p):
    """The neighbourhood that exists, piece by piece. Its hill moves to the hill of the map."""
    known = json.loads((ROOT/'target/usd_city_stage/assets.json').read_text())
    c, _, _ = terminal.make(known)
    extra = {q.stem.split('-', 1)[1] for q in KITS['extra'].glob('*.glb') if '-lod' not in q.stem}
    for (name, lod, paint), (x, y, z), turn, size in c.placed:
        if z < -14:
            y += float(p.ground(x, z))-terminal.terrace(x, z)
        p.add(p.file(('extra:' if name in extra else 'old:')+name, lod, paint), x, y, z, turn, (size,)*3)
    return len(c.placed), c


def plaza(p):
    def put(name, x, y, z=0., turn=0., tip=0., size=(1, 1, 1)):
        far = hypot(x, y)
        small = name.startswith('old:') or name in ('square-path', 'cobble-street')
        sx, sz = MIDDLE[0]+x, MIDDLE[1]-y
        base = min(0., float(p.ground(sx, sz))) if abs(x) > 70 else 0.
        p.add(p.file(name, 1 if far > 62 and not small else 0), sx, z+base, sz, turn, (size[0], size[2], size[1]))
    town.square(put)
    town.blocks(put)


def nearest(line, x, z):
    return site.nearest(x, z, line)[0]


def rest(p):
    """The bridge, the raised track to the south, and the houses of the old town as far as one sees them."""
    data = p.map.data
    river = [(q[0]-X0, q[1]-Z0, q[2]-H0, q[3]) for q in next(r for r in data['rivers'] if r['id'] == 'rio_de_las_flores')['points']]
    near = [q for q in river if hypot(q[0]-MIDDLE[0], q[1]-MIDDLE[1]) < 1500]
    way = atan2(11.5, 72)
    for i in range(6):
        t = 6+12*i
        p.add(p.file('old-bridge'), 333+t*np.cos(way), .02, 148+t*np.sin(way), -way)
    for x in np.arange(189, 333, 6.):
        p.add(p.file('old:road-straight'), x, 0, 147)
        p.add(p.file('old:road-straight'), x, -.01, 153)
    for x in np.arange(187.5, 326, 3.):
        p.add(p.file('old:sidewalk'), x, 0, 157.5, pi)
    red = [(q[0]-X0, q[1]-Z0) for q in data['metro'][0]['points']][::-1]
    path = np.array([q for q in red if q[1] > 200 and hypot(q[0]-93, q[1]-93) < 900])
    path = np.concatenate([[(93, 225.)], path[path[:, 1] > 232]])
    along = np.r_[0, np.cumsum(np.hypot(*np.diff(path, axis=0).T))]
    for s in np.arange(6, along[-1], 12.):
        a, b = (np.array([np.interp(s+d, along, path[:, k]) for k in (0, 1)]) for d in (-6, 6))
        m = (a+b)/2
        p.add(p.file('extra:metro-track', 1), *(m[0], float(p.ground(*m)), m[1]), atan2(-(b-a)[1], (b-a)[0]))
    main = [[(q[0]-X0, q[1]-Z0) for q in r['points']] for r in data['roads'] if r['id'] in ('carretera_del_valle', 'avenida_de_la_terminal', 'carretera_del_rio', 'carretera_del_desierto', 'carretera_de_los_andes')]
    rng = np.random.default_rng(77)
    count = 0
    for gx in range(-16, 24):
        for gz in range(-16, 22):
            x0, z0 = gx*42+6, gz*36+9
            x1, z1 = x0+36, z0+30
            cx, cz = (x0+x1)/2, (z0+z1)/2
            far = hypot(cx-MIDDLE[0], cz-MIDDLE[1])
            if far > TOWN or (-8 < x1 and x0 < 186 and -14 < z1 and z0 < 183) or (186 <= x1 and x0 < 333 and -6 < z1 and z0 < 150) or (-95 < x1 and x0 < 250 and -150 < z0 < 0):
                continue
            px, pz = (v.ravel() for v in np.meshgrid(np.linspace(x0, x1, 4), np.linspace(z0, z1, 4)))
            h = p.ground(px, pz)
            if np.ptp(h) > 2.6 or (p.map.ground(px+X0, pz+Z0) != 'urban').any():
                continue
            if min(nearest([q[:2] for q in near], a, b) for a, b in zip(px, pz)) < 41 or min(nearest(r, a, b) for r in main for a, b in zip(px, pz)) < 11:
                continue
            lod = 1 if far < 190 else 2

            def put(name, x, y, z=0., turn=0., tip=0., size=(1, 1, 1)):
                sz = -y
                p.add(p.file(name, lod), x, z+float(p.ground(x, sz)), sz, turn, (size[0], size[2], size[1]))
            town.block(put, x0, -z1, x1, -z0, rng)
            count += 1
    for x0, x1 in ((189, 225), (231, 267), (273, 309)):  # the south side of the Carretera
        def put(name, x, y, z=0., turn=0., tip=0., size=(1, 1, 1)):
            p.add(p.file(name, 1), x, z+float(p.ground(x, -y)), -y, turn, (size[0], size[2], size[1]))
        town.block(put, x0, -183, x1, -160, rng)
    bushes(p, near, main, rng)
    return near, count


def bushes(p, river, main, rng):
    """Dry shrubs and some trees where nobody has built: the slopes of the hill and the banks of the river."""
    built = np.array([(r[1], r[3]) for r in p.rows])
    tree = cKDTree(built)
    spots = np.stack([rng.uniform(-420, 900, 9000), rng.uniform(-600, 700, 9000)], 1)
    spots = spots[tree.query(spots)[0] > 8]
    line = np.array([q[:2] for q in river])
    wet = cKDTree(dense(line)).query(spots)[0]
    for (x, z), d in zip(spots[wet > 33], wet[wet > 33]):
        if min(nearest(r, x, z) for r in main) < 11:
            continue
        green = d < 52
        kind = rng.choice(('carrizo-cane', 'pajaro-bobo', 'molle-young', 'tola-shrub') if green else ('tola-shrub', 'tola-shrub', 'ichu-grass', 'candelabro-cactus', 'molle-young'))
        far = hypot(x-MIDDLE[0], z-MIDDLE[1])
        s = rng.uniform(.8, 1.5)
        p.add(p.file('plant:'+kind, 1 if far < 200 else 2), x, float(p.ground(x, z))-.05, z, rng.uniform(0, 6), (s, s, s))


def spread(fine, step, far, grow=1.07):
    """Coordinates that are close together in the middle and far apart at the edge."""
    out, d = list(np.arange(0, fine, step)), step
    while out[-1] < far:
        d = min(d*grow, 400)
        out.append(out[-1]+d)
    a = np.array(out)
    return np.r_[-a[:0:-1], a]


COLOURS = dict(urban=(.47, .39, .30), farmland=(.27, .33, .14), desert=(.60, .49, .34), scrub=(.47, .42, .28), rock=(.43, .37, .31), stones=(.55, .51, .45), pasture=(.55, .47, .28), beach=(.66, .58, .44), snow=(.85, .86, .88), forest=(.16, .24, .11), swamp=(.22, .28, .15))


def land(p):
    """The ground of the map, 5 m apart near the square and 400 m at the Andes, with a colour for each point."""
    data = p.map.data
    f = data['frame']
    xs, zs = spread(430, 5, 31000)+230, spread(430, 5, 31000)+75
    xs, zs = xs[(xs+X0 > f['x0']+30) & (xs+X0 < f['x1']-30)], zs[(zs+Z0 > f['z0']+30) & (zs+Z0 < f['z1']-30)]
    x, z = np.meshgrid(xs, zs)
    y = p.ground(x, z)
    on = (x > -3) & (x < 333) & (z > -3) & (z < 163)
    y = np.where(on & (x > 186), np.maximum(y, 0), y)-.1-.06*on  # the road stands on a bank of earth up to the bridge
    kinds = p.map.ground(x+X0, z+Z0)
    colour = np.full(x.shape+(3,), .42)
    for k, c in COLOURS.items():
        colour[kinds == k] = c
    rng = np.random.default_rng(5)
    colour = np.stack([site_blur(colour[..., i]) for i in range(3)], -1)*(.93+.14*rng.random(x.shape))[..., None]
    grid = np.stack([x, y, z], -1)
    return grid, colour


def site_blur(a):
    k = np.array([.25, .5, .25])
    for axis in (0, 1):
        a = np.apply_along_axis(lambda v: np.convolve(np.pad(v, 1, 'edge'), k, 'valid'), axis, a)
    return a


def ribbon(line, wide, high):
    """A strip along a line: rows of three points. `high` gives the height of a point."""
    a = np.array([q[:2] for q in line], float)
    way = np.gradient(a, axis=0)
    way /= np.hypot(*way.T)[:, None]
    side = np.stack([-way[:, 1], way[:, 0]], 1)
    wide = np.broadcast_to(wide, len(a))[:, None]
    rows = [a-side*wide/2, a, a+side*wide/2]
    return np.stack([np.stack([r[:, 0], high(r[:, 0], r[:, 1]), r[:, 1]], 1) for r in rows], 1)


def dense(line, step=6.):
    a = np.array([q[:2] for q in line], float)
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(a, axis=0).T))]
    t = np.arange(0, s[-1], step)
    return np.stack([np.interp(t, s, a[:, 0]), np.interp(t, s, a[:, 1])], 1)


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    p = Place()
    n, c = old_terminal(p)
    plaza(p)
    k = len(p.rows)
    river, blocks = rest(p)
    grid, colour = land(p)
    w = np.array(river)
    water = ribbon(river, w[:, 3]+5, lambda x, z: np.array(w[:, 2]))
    roads = {}
    over = lambda x, z: p.ground(x, z)+.05
    for r in p.map.data['roads']:
        line = dense([(q[0]-X0, q[1]-Z0) for q in r['points']])
        line = line[np.hypot(line[:, 0]-MIDDLE[0], line[:, 1]-MIDDLE[1]) < 3000]
        if r['kind'] == 'street' or len(line) < 3:
            continue
        if r['id'] == 'carretera_del_valle':
            roads['carretera_west'] = ribbon(line[line[:, 0] < -3], 13, over)
            east = line[line[:, 0] > 406]
            roads['carretera_east'] = ribbon(np.concatenate([[(403.9, 159.3)], east]), 9, over)
            continue
        if r['id'] == 'avenida_de_la_terminal':
            line = line[line[:, 1] > 187]
        roads[r['id']] = ribbon(line, min(r['width'], 16), over)
    files = sorted({r[0] for r in p.rows})
    at = {f: i for i, f in enumerate(files)}
    np.savez_compressed(out/'place.npz', index=np.array([at[r[0]] for r in p.rows], np.int32), at=np.array([r[1:] for r in p.rows], np.float32), ground=grid.astype(np.float32), colour=colour.astype(np.float32), water=water.astype(np.float32),
                        **{'road_'+k_: v.astype(np.float32) for k_, v in roads.items()})
    (out/'place.json').write_text(json.dumps(dict(files=files, middle=MIDDLE, map=dict(x=X0, z=Z0, height=H0), groups=dict(terminal=n, square=k-n, town=len(p.rows)-k), lamps=c.lamps), indent=1)+'\n')
    print(f'{len(p.rows)} pieces of {len(files)} files: {n} of the terminal, {k-n} round the square, {len(p.rows)-k} in {blocks} blocks beyond. Ground {grid.shape[:2]}, {len(roads)} roads')


if __name__ == '__main__':
    main(Path(sys.argv[1]))
