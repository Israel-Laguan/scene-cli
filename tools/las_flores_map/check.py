"""Check the map against the brief. Reads only map.json, height.png, ground.png and scenes/*.png. Ends with an error if anything is wrong.

    target/venv/bin/python tools/las_flores_map/check.py [folder]
"""
import json
from math import hypot
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageDraw

folder = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent
data = json.loads((folder/'map.json').read_text())
H, F = data['height'], data['frame']
height = np.array(Image.open(folder/H['file'])).astype(float)*H['unit']+H['lowest']
ground = np.array(Image.open(folder/data['ground']['file']))
places = {p['id']: p for p in data['places']}
STEP = H['step']
MOST = dict(highway=.12, artery=.12, road=.14, street=.12, track=.14, mountain=.18)
ON_WATER = {'rio_grande_dam', 'san_miguel_dam', 'rio_de_las_flores', 'isla_de_oro'}
WILD = {'forest_and_swamps', 'rio_de_las_flores'}  # Nature, in no district.
failed = []


def check(ok, text):
    print('ok  ' if ok else 'FAIL', text)
    if not ok:
        failed.append(text)


def between(g, c, r):
    """Values of a grid between its pixels."""
    c, r = np.clip(c, 0, g.shape[1]-1.001), np.clip(r, 0, g.shape[0]-1.001)
    i, j = r.astype(int), c.astype(int)
    u, v = r-i, c-j
    return (g[i, j]*(1-v)+g[i, j+1]*v)*(1-u)+(g[i+1, j]*(1-v)+g[i+1, j+1]*v)*u


def at(x, z):
    """Height of the ground in height.png."""
    return between(height, (np.asarray(x, float)-F['x0'])/STEP-.5, (np.asarray(z, float)-F['z0'])/STEP-.5)


def fine(scene):
    """The same in the finer patch of a scene."""
    t = scene['terrain']
    g = np.array(Image.open(folder/t['file'])).astype(float)*t['unit']+t['lowest']
    return lambda x, z: between(g, (np.asarray(x, float)-t['x0'])/t['step']-.5, (np.asarray(z, float)-t['z0'])/t['step']-.5)


def kind_at(x, z):
    return data['ground']['kinds'][ground[int((z-F['z0'])//STEP), int((x-F['x0'])//STEP)]]


def inside(x, z, ring):
    a = np.array(ring)
    b = np.roll(a, -1, 0)
    with np.errstate(divide='ignore', invalid='ignore'):
        hit = ((a[:, 1] > z) != (b[:, 1] > z)) & (x < (b[:, 0]-a[:, 0])*(z-a[:, 1])/(b[:, 1]-a[:, 1])+a[:, 0])
    return hit.sum() % 2 == 1


def within(x, z, d):
    return any(inside(x, z, p) for p in d['polygons']) and not any(inside(x, z, p) for p in d['holes'])


def line_distance(x, z, line):
    p = np.array(line, float)[:, :2]
    a, d = p[:-1], np.diff(p, axis=0)
    t = np.clip(((np.array((x, z))-a)*d).sum(1)/np.maximum((d*d).sum(1), 1e-9), 0, 1)
    return np.hypot(*(a+t[:, None]*d-(x, z)).T).min()


def meets(a, b):
    """Where two lines cross."""
    a, b = np.array(a, float)[:, :2], np.array(b, float)[:, :2]
    out, r = [], np.diff(a, axis=0)
    for q, e in zip(b, b[1:]):
        s = e-q
        cross = r[:, 0]*s[1]-r[:, 1]*s[0]
        with np.errstate(divide='ignore', invalid='ignore'):
            t = ((q-a[:-1])[:, 0]*s[1]-(q-a[:-1])[:, 1]*s[0])/cross
            u = ((q-a[:-1])[:, 0]*r[:, 1]-(q-a[:-1])[:, 1]*r[:, 0])/cross
        for i in np.nonzero((t >= 0) & (t <= 1) & (u >= 0) & (u <= 1))[0]:
            out.append(a[i]+t[i]*r[i])
    return out


def area(ring):
    x, z = np.array(ring).T
    return abs(np.dot(x, np.roll(z, 1))-np.dot(z, np.roll(x, 1)))/2e6


def paint(rings, holes=()):
    image = Image.new('1', height.shape[::-1])
    pen = ImageDraw.Draw(image)
    for shapes, value in ((rings, 1), (holes, 0)):
        for p in shapes:
            pen.polygon([((x-F['x0'])/STEP-.5, (z-F['z0'])/STEP-.5) for x, z in p], fill=value)
    return np.array(image)


def share(rows, cols, *kinds):
    """How much of the land of a part is of some kinds, or of the whole part if one of them is the ocean."""
    part = ground[rows, cols]
    part = part if 'ocean' in kinds else part[part != 0]
    return np.isin(part, [data['ground']['kinds'].index(k) for k in kinds]).mean()


# ---- Fixed.
print('The four sides, and what lies where')
check(F == dict(x0=-34000, z0=-36000, x1=38000, z1=16000), f'the frame is {F}')
col, row = (lambda x: int((x-F['x0'])//STEP)), (lambda z: int((z-F['z0'])//STEP))
north = height[:row(-35800)]
check(height[:row(-35000)].mean() > 1500 and np.percentile(north, 5) >= 1500 and north.max() <= 3000, f'Andes in the north: the first 200 m are {np.percentile(north, 5):.0f} to {north.max():.0f} m high (5% are lower, in the valleys)')
west, east = share(np.s_[row(-24000):], np.s_[:col(-28000)], 'forest', 'swamp'), share(np.s_[row(-14000):], np.s_[col(30000):], 'desert')
check(west > .6, f'forest in the west: {west:.0%} of the land west of x = -28000 below the mountains is forest or swamp')
check(east > .6, f'desert in the east: {east:.0%} of the land east of x = 30000 below the mountains')
south = share(np.s_[row(13000):], np.s_[:], 'ocean')
check(south > .85 and height[-5:, :col(36000)].mean() < -50, f'ocean in the south: {south:.0%} of the last 3 km, and the south edge is {height[-5:, :col(36000)].mean():.0f} m')
coast = np.array(data['coast'])
turn = np.degrees(np.arctan2(coast[-1, 1]-coast[0, 1], coast[-1, 0]-coast[0, 0]))
fit = np.polyfit(coast[:, 0], coast[:, 1], 1)
bays = coast[:, 1]-np.polyval(fit, coast[:, 0])
check(20 <= turn <= 30 and 20 <= np.degrees(np.arctan(fit[0])) <= 30, f'the coast falls {turn:.1f} degrees from the north-west to the south-east (best line {np.degrees(np.arctan(fit[0])):.1f})')
check(coast[0, 0] == F['x0'] and coast[-1, 0] == F['x1'] and bays.max() > 500 and bays.min() < -500 and (np.diff(np.sign(bays)) != 0).sum() >= 8, f'it has bays and headlands, {bays.min():.0f} to {bays.max():.0f} m from that line')
check(line_distance(0, 0, coast) < 100, f'it passes {line_distance(0, 0, coast):.0f} m from the port at (0, 0)')
wtc, old, port, airport = (places[k] for k in ('world_trade_center', 'old_las_flores', 'puerto_de_las_flores', 'aeropuerto_internacional_de_las_flores'))
city = next(d for d in data['districts'] if d['id'] == 'city')
cx = np.array(city['polygons'][0])[:, 0]
check(wtc['x'] <= -1000 and cx.max() <= -1000, f"city centre at x = {wtc['x']}, and its whole district west of x = {cx.max():.0f}")
ox = np.array(data['sectors'][0]['polygon'])[:, 0]
check(old['x'] >= 1000 and ox.min() >= 1000, f"Old Las Flores at x = {old['x']}, and all of it east of x = {ox.min():.0f}")
middle_ = {d['id'] for t in np.linspace(0, 1, 300) for d in data['districts'] if within(wtc['x']+t*(old['x']-wtc['x']), wtc['z']+t*(old['z']-wtc['z']), d)}-{'city', 'south'}
check({'central', 'industrial'} <= middle_, f'districts between the two centres: {sorted(middle_)}')
runway = data['runway']
middle = np.mean([runway['a'], runway['b']], 0)
check(abs(airport['x']) <= 250 and abs(middle[0]) <= 250 and airport['z'] < -5000, f"airport on the axis (x = {airport['x']}, runway {middle[0]:.0f}) and {-airport['z']/1000:.1f} km inland")
check(abs(port['x']) <= 250 and abs(port['z']) <= 250, f"port where the axis meets the sea ({port['x']}, {port['z']})")

# ---- Districts.
print('Districts')
count = np.zeros(height.shape, 'u1')
for d in data['districts']:
    closed = all(r[0] == r[-1] and len(r) > 3 for r in d['polygons']+d['holes'])
    size = sum(map(area, d['polygons']))-sum(map(area, d['holes']))
    lore = d['lore_km2']
    check(closed and abs(size-d['area_km2']) < .05 and (lore is None or abs(size/lore-1) <= .25), f"{d['id']}: closed, {size:.1f} km2, lore {lore}"+('' if lore is None else f' ({size/lore-1:+.0%})'))
    count += paint(d['polygons'], d['holes'])
# The border itself is painted by both neighbours, one pixel wide. A real overlap is wider, and stays after thinning.
twice = count > 1
thick = twice & np.roll(twice, 2, 0) & np.roll(twice, -2, 0) & np.roll(twice, 2, 1) & np.roll(twice, -2, 1)
check(not thick.any(), f'no overlap: {thick.sum()*STEP**2} m2')
check(len(data['districts']) == 11, f"{len(data['districts'])} districts")
for s in data['sectors']:
    if s['lore_km2'] is None:
        continue
    check(abs(area(s['polygon'])/s['lore_km2']-1) <= .25, f"sector {s['id']}: {area(s['polygon']):.1f} km2, lore {s['lore_km2']}")

# ---- Places.
print('Places')
check(len(places) == len(data['places']) == 87, f'{len(places)} places')
farms = [p for p in places.values() if p.get('invented')]
check(8 <= len(farms) <= 12 and all(p['district'] == 'south' for p in farms), f'{len(farms)} of them are ranches, farms and hamlets that are invented')
kinds = {'landmark', 'neighbourhood', 'transport', 'nature', 'industry', 'commerce', 'culture', 'government', 'education', 'leisure'}
wrong = [p['id'] for p in places.values() if p['kind'] not in kinds or not p['front']]
check(not wrong, f'every place has a kind and a front {wrong}')
by_id = {d['id']: d for d in data['districts']}
wrong = [p['id'] for p in places.values() if not (p['district'] is None and p['id'] in WILD or p['district'] and within(p['x'], p['z'], by_id[p['district']]))]
check(not wrong, f'every place lies in its district {wrong}')
wrong = [p['id'] for p in places.values() if p['id'] not in ON_WATER and (kind_at(p['x'], p['z']) in ('ocean', 'river') or at(p['x'], p['z']) < .5)]
check(not wrong, f'every place is on land {wrong}')
wrong = [p['id'] for p in places.values() if abs(at(p['x'], p['z'])-p['height']) > .3]
check(not wrong, f'every height is the height of the terrain {wrong}')
rows = list(places.values())
pairs = sorted((hypot(a['x']-b['x'], a['z']-b['z']), a['id'], b['id']) for i, a in enumerate(rows) for b in rows[:i])
check(pairs[0][0] >= 150, f'the two nearest places are {pairs[0][0]:.0f} m apart: {pairs[0][1]}, {pairs[0][2]}')
low = []
for p in places.values():
    for r in data['rivers']:
        q = np.array(r['points'])
        k = np.hypot(*(q[:, :2]-(p['x'], p['z'])).T).argmin()
        if p['id'] not in ON_WATER and hypot(*(q[k, :2]-(p['x'], p['z']))) < 400 and p['height'] < q[k, 2]+2:
            low.append(p['id'])
check(not low, f'places near a river stand at least 2 m above its water {low}')

# ---- Water.
print('Water')
rivers = {r['id']: r for r in data['rivers']}
main = np.array(rivers['rio_de_las_flores']['points'])
check(main[0, 2] > 1500 and at(main[0, 0], main[0, 1]) > 1500, f'the river starts at {main[0, 2]:.0f} m')
walls = [lake['wall']['points'] for lake in data['lakes']]
for r in data['rivers']:
    p = np.array(r['points'])
    bed = at(p[:, 0], p[:, 1])
    lakes = np.array([any(inside(x, z, lake['polygon']) for lake in data['lakes']) for x, z in p[:, :2]])
    check((np.diff(p[:, 2]) <= 1e-6).all(), f"{r['id']}: water never rises, {p[0, 2]:.1f} to {p[-1, 2]:.1f} m in {len(p)} points")
    # Sampled between pixels, a bed of steep small steps is uneven by a little, so a rise of 0.5 m is allowed on the way down.
    rise = (bed-np.minimum.accumulate(bed)).max()
    check(rise <= .5, f"{r['id']}: the bed in height.png goes down all the way (largest rise {rise:.2f} m)")
    check((bed <= p[:, 2]+.05).all(), f"{r['id']}: the bed is below the water at every point (worst {(bed-p[:, 2]).max():.2f} m)")
    ok = (np.diff(p[:, 3]) >= -.6).all() or r['into'] and r['id'].startswith('delta')
    check(ok, f"{r['id']}: gets wider, {p[0, 3]:.0f} to {p[-1, 3]:.0f} m")
    if r['into'] and not r['id'].startswith('delta'):
        other = np.array(rivers[r['into']]['points'])
        k = np.hypot(*(other[:, :2]-p[-1, :2]).T).argmin()
        check(hypot(*(other[k, :2]-p[-1, :2])) < 30 and abs(other[k, 2]-p[-1, 2]) < .5, f"{r['id']} ends in {r['into']}")
        a, b = p[-1, :2]-p[-8, :2], other[min(k+6, len(other)-1), :2]-other[max(k-6, 0), :2]
        angle = np.degrees(np.arccos(np.dot(a, b)/hypot(*a)/hypot(*b)))
        check(angle < 75, f"{r['id']} joins at {angle:.0f} degrees, pointing downstream")
mouths = [r for i, r in rivers.items() if i.startswith('delta')]
check(len(mouths) >= 2 and all(kind_at(*np.add(r['points'][-1][:2], (0, 90))) == 'ocean' and hypot(*np.subtract(r['points'][0][:2], main[-1, :2])) < 5 for r in mouths), f'the delta has {len(mouths)} mouths, from the river to the sea')
d = line_distance(old['x'], old['z'], main)
check(d <= 500, f'the river passes {d:.0f} m from Old Las Flores')
check(within(main[-1, 0], main[-1, 1], by_id['port']), f'the river reaches the Port District at ({main[-1, 0]:.0f}, {main[-1, 1]:.0f})')
farm = places['agricultural_valley']
check(line_distance(farm['x'], farm['z'], main) < 1000 and 3000 < farm['x'] < old['x'], 'the valley lies on the river, between the delta and Old Las Flores')
check(not any(within(x, z, city) for x, z in main[:, :2]) and not meets([runway['a'], runway['b']], main), 'the river cuts neither the city centre nor the runway')
for lake in data['lakes']:
    wet = paint([lake['polygon']])
    check((height[wet] < lake['level']).mean() > .93, f"{lake['id']}: {(height[wet] < lake['level']).mean():.1%} of it lies below its level of {lake['level']} m")
    dam = places[lake['dam']]
    check(line_distance(dam['x'], dam['z'], lake['wall']['points']) < 60, f"{lake['dam']} stands at its lake")

# ---- Roads.
print('Roads')
check(all(b['road'] in {r['id'] for r in data['roads']} for b in data['bridges']), f"{len(data['bridges'])} bridges, each on a road")
lake_wet = [paint([lake['polygon']]) for lake in data['lakes']]
for r in data['roads']:
    p = np.array(r['points'])
    s = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p[:, :2], axis=0).T))])
    t = np.arange(0, s[-1], 20)
    line = np.stack([np.interp(t, s, p[:, k]) for k in range(3)], 1)
    grade = abs(line[3:, 2]-line[:-3, 2]).max()/60
    bridges = [b for b in data['bridges'] if b['road'] == r['id']]
    lost = [tuple(q.round()) for v in data['rivers'] for q in meets(p, v['points']) if not any(hypot(q[0]-b['x'], q[1]-b['z']) < 60 for b in bridges)]
    far = np.ones(len(line), bool)
    for b in bridges:
        far &= np.hypot(line[:, 0]-b['x'], line[:, 1]-b['z']) > b['length']/2+70
    off = abs(at(line[:, 0], line[:, 1])-line[:, 2])[far].max()
    drowned = sum(w[int((z-F['z0'])//STEP), int((x-F['x0'])//STEP)] for w in lake_wet for x, z in line[:, :2])
    check(grade < MOST[r['kind']] and not lost and off < (8 if r['kind'] == 'mountain' else 4) and not drowned, f"{r['id']}: steepest {grade:.1%} in 60 m, at most {off:.1f} m from the ground, {len(bridges)} bridges"+(f', crosses water without a bridge at {lost}' if lost else '')+(', runs through a lake' if drowned else ''))
ring = next(r for r in data['roads'] if r['id'] == 'circunvalacion_las_flores')
check(hypot(*np.subtract(ring['points'][0][:2], ring['points'][-1][:2])) < 1 and inside(wtc['x'], wtc['z'], [p[:2] for p in ring['points']]), 'the Circunvalación is a closed ring around the centre')
lonely = []
for p in places.values():
    d = min(line_distance(p['x'], p['z'], r['points']) for r in data['roads'])
    if d > 750 and p['id'] not in ('isla_de_oro',):
        lonely.append((p['id'], round(d)))
check(not lonely, f'every place but the island has a road within 750 m {lonely}')
naciones = np.array(next(r for r in data['roads'] if r['id'] == 'avenida_de_las_naciones')['points'])
red = next(m for m in data['metro'] if m['id'] == 'linea_1_roja')
apart = [line_distance(x, z, red['points']) for x, z, _ in naciones if -11100 < z < -5750]
check(max(apart) < 40, f'Línea 1 follows Avenida de las Naciones from z = -11100 to -5750 (at most {max(apart):.0f} m apart)')
check(len(data['metro']) == 3 and all(line_distance(s['x'], s['z'], m['points']) < 60 for m in data['metro'] for s in m['stations']), f"3 metro lines with {sum(len(m['stations']) for m in data['metro'])} stops on them")

# ---- Runway and port.
print('Airport and port')
a, b = np.array(runway['a'], float), np.array(runway['b'], float)
length = hypot(*(b-a))
way = (b-a)/length
side = np.array((-way[1], way[0]))
t, w = np.meshgrid(np.arange(-60, length+61, 10), np.arange(-40, 41, 10))
strip = at(a[0]+t*way[0]+w*side[0], a[1]+t*way[1]+w*side[1])
check(length >= 2500, f'the runway is {length:.0f} m long')
check(np.ptp(strip) < 5, f'its ground varies by {np.ptp(strip):.2f} m')
houses = [d for d in data['districts'] if 'houses' in d['what'] or d['what'] in ('centre', 'beach towns') or d['id'] == 'south']
bad = [d['id'] for end, out in ((a, -way), (b, way)) for d in houses for u in range(0, 1001, 50) for v in (-300, 0, 300) if within(*(end+out*u+side*v), d)]
homes = [p['id'] for p in rows if p['kind'] == 'neighbourhood' for end, out in ((a, -way), (b, way)) if 0 < np.dot((p['x'], p['z'])-end, out) < 1000 and abs(np.dot((p['x'], p['z'])-end, side)) < 300]
check(not bad and not homes, f'no houses for 1 km beyond its ends {sorted(set(bad+homes))}')
free = max(at(*(end+out*u)).item()-runway['height']-u*.02 for end, out in ((a, -way), (b, way)) for u in range(60, 3001, 20))
check(free < 0.5, f'free air for 3 km at both ends: nothing above a slope of 1 in 50 (closest {free:.1f} m)')
for q in data['port']['piers']:
    check(at(q['b'][0], q['b'][1]+40) < -10 and kind_at(*np.array(q['b'], int)) == 'ocean', f"{q['id']}: {-at(q['b'][0], q['b'][1]+40):.0f} m of water at its end")
check(min(line_distance(port['x'], port['z'], r['points']) for r in data['roads']) < 200 and min(line_distance(port['x'], port['z'], r['points']) for r in data['rail']) < 300, 'the port has a road and rail')

# ---- Scenes.
print('Scenes')
for s in data['scenes']:
    (x, z), (w, d) = s['origin'], s['size']
    rows_, cols = np.s_[int((z-F['z0'])//STEP):int((z+d-F['z0'])//STEP)], np.s_[int((x-F['x0'])//STEP):int((x+w-F['x0'])//STEP)]
    p = places[s['place']]
    stops = {q['name']: q for m in data['metro'] for q in m['stations']}
    p, named = (stops[s['station']], s['station']) if 'station' in s else (p, s['place'])
    holds = x <= p['x'] <= x+w and z <= p['z'] <= z+d
    check(holds and share(rows_, cols, s['ground']) > .15, f"{s['id']}: holds {named}, and {share(rows_, cols, s['ground']):.0%} of it is {s['ground']}")
    wild = p.get('kind') == 'nature' or s['place'] == 'rio_grande_dam' or s['id'] == 'campos'
    check(s.get('kit') in ((None,) if wild else ('vieja', 'nueva')), f"{s['id']}: kit {s.get('kit')}")
    t, g = s['terrain'], fine(s)
    u = np.linspace(0, 1, 25)
    gap = max(abs(g(x-190+u*(w+380), z_)-at(x-190+u*(w+380), z_)).max() for z_ in (z-190, z+d+190))
    reach = t['x0'] <= x and t['z0'] <= z and t['x0']+t['columns']*t['step'] >= x+w and t['z0']+t['rows']*t['step'] >= z+d
    check(reach and t['step'] <= 5 and gap < 4, f"{s['id']}: {t['file']} covers it at {t['step']} m, and meets height.png at its edge (within {gap:.1f} m)")
boxes = [(s['id'], *s['origin'], *np.add(s['origin'], s['size'])) for s in data['scenes']]
over = [(a[0], b[0]) for i, a in enumerate(boxes) for b in boxes[:i] if a[1] < b[3] and b[1] < a[3] and a[2] < b[4] and b[2] < a[4]]
check(not over, f'no scene overlaps another {over}')

# The scene that exists, with the numbers of its stage. Its ground is that of its patch.
s = next(s for s in data['scenes'] if s['id'] == 'terminal_vieja_las_flores')
at_ = fine(s)
(x, z), size = s['origin'], s['size'][0]
check(s['size'] == [186, 186] and s['kit'] == 'vieja' and within(x+93, z+93, by_id['south']) and inside(x+93, z+93, data['sectors'][0]['polygon']), f'the scene that exists is at ({x}, {z}) in Vieja Las Flores')


def off_line(line, along, value, low, high):
    """How far a line strays from axis `along` = value between low and high, or a lot if it is not there all the way."""
    p = np.array(line, float)[:, :2]
    t = p[:, 1-along]
    if t[0] > t[-1]:
        p, t = p[::-1], t[::-1]
    if t.min() > low+1 or t.max() < high-1:
        return 999
    u = np.linspace(low, high, 60)
    return min(abs(np.interp(u, t, p[:, along])-value).max(), 999) if (np.diff(t) >= 0).all() else near_part(p, along, value, low, high)


def near_part(p, along, value, low, high):
    """The same for a line that turns back elsewhere: each step of the axis needs a point of the line near it."""
    return max(line_distance(*((value, u) if along == 0 else (u, value)), p) for u in np.linspace(low, high, 60))


lines = {r['id']: r['points'] for r in data['roads']}
d = off_line(lines['avenida_de_la_terminal'], 0, x+93, z, z+size)
check(d < 2, f'Avenida de la Terminal runs through it at scene x = 93 (at most {d:.1f} m off)')
d = off_line(red['points'], 0, x+93, z-40, z+size+40)
check(d < 2, f'Línea 1 runs over it, and 40 m past both edges (at most {d:.1f} m off)')
stop = red['stations'][-1]
check(stop['name'] == s['station'] and 87 <= stop['z']-z <= 135 and abs(stop['x']-x-93) < 2, f"the last stop of Línea 1 is at scene ({stop['x']-x}, {stop['z']-z}), between z = 87 and 135")
for v in (3, 39, 75, 147, 183):
    best = min((off_line(q, 1, z+v, x-30, x+size+30), i) for i, q in lines.items())
    check(best[0] < 2, f'a road leaves to the east and west at scene z = {v}: {best[1]} ({best[0]:.1f} m off)')
for v in (3, 45, 141, 183):
    best = min((off_line(q, 0, x+v, z-10, z+size+30), i) for i, q in lines.items())
    check(best[0] < 2, f'a road leaves to the north and south at scene x = {v}: {best[1]} ({best[0]:.1f} m off)')
u, v = np.meshgrid(np.arange(0, size+1, 6), np.arange(0, size+1, 6))
flat = at_(x+u, z+v)
check(np.ptp(flat) < 1 and abs(flat.mean()-s['height']) < .5, f"its ground varies by {np.ptp(flat):.2f} m, at {s['height']} m")
across = x+np.arange(33, size, 20)
foot, top = at_(across, np.full(len(across), z-15.))-s['height'], at_(across, np.full(len(across), z-150.))-s['height']
check(abs(foot).max() < 2 and at_(x+93, z-35)-s['height'] > .3 and top.min() > 30 and 40 <= at_(x+93, z-150)-s['height'] <= 52, f"the hill begins 20 m north of it, and 150 m north of it is {at_(x+93, z-150)-s['height']:.0f} m above it ({top.min():.0f} m at the sides)")
k = np.hypot(*(main[:, :2]-(x+93, z+93)).T).argmin()
check(flat.min() > main[k, 2]+2, f'it stands {flat.min()-main[k, 2]:.1f} m above the river, which is {hypot(*(main[k, :2]-(x+93, z+93))):.0f} m from its middle')
market = places['mercado_central']
check(not any(hypot(h['x']-market['x'], h['z']-market['z']) < 800 for h in data['hills']) and not data.get('tunnels'), 'no hill and no tunnel at Mercado Central')

# ---- The long way to Vieja Las Flores.
print('The drive and the farms')
plaza, drive = places['plaza_de_la_constitucion'], data['drives'][0]
d = hypot(stop['x']-plaza['x'], stop['z']-plaza['z'])
check(30000 <= d <= 36000 and -15000 <= plaza['x'] <= -11000 and 18000 <= stop['x'] <= 23000, f"{d/1000:.1f} km from the Plaza (x = {plaza['x']}) to the terminal (x = {stop['x']})")
whole = []  # Along the roads in the data, with the speeds of the brief.
for i in drive['roads']:
    p = np.array(lines[i])
    a = np.hypot(*(p[:, :2]-(drive['points'][0]['x'], drive['points'][0]['z'])).T).argmin() if i == drive['roads'][0] else 0
    b = np.hypot(*(p[:, :2]-(drive['points'][-1]['x'], drive['points'][-1]['z'])).T).argmin()+1 if i == drive['roads'][-1] else len(p)
    whole.append(p[a:b])
way = np.vstack(whole)
steps = np.hypot(*np.diff(way[:, :2], axis=0).T)
check(steps.max() < 60 and line_distance(plaza['x'], plaza['z'], way) < 400 and line_distance(stop['x'], stop['z'], way) < 100, f'the roads {drive["roads"]} join, from the Plaza to the terminal')
sectors = {q['id']: q for q in data['sectors']}
in_ = lambda name, x_, z_: inside(x_, z_, sectors[name]['polygon']) if name in sectors else within(x_, z_, by_id[name])
town = np.array([any(in_(k, x_, z_) for k in ('city', 'central', 'southeast', 'industrial', 'afueras', 'vieja_las_flores')) for x_, z_ in way[1:, :2]])
minutes = (steps/1000/np.where(town, 40, 80)*60).sum()
check(40 <= minutes <= 60 and abs(minutes-drive['minutes']) < 1, f"{minutes:.1f} minutes by car for {steps.sum()/1000:.1f} km, {steps[town].sum()/1000:.1f} km of them in town (the data says {drive['minutes']})")
km = np.array([p['km'] for p in drive['points']])
check(np.allclose(np.diff(km)[:-1], .5) and all(p['left'] and p['right'] and abs(at(p['x'], p['z'])-p['height']) < 4 for p in drive['points']), f'the drive has {len(km)} points, one for every 500 m')
# Línea 1 again from its points: the speeds of `train`, and a stop at each station on the way.
p, train = np.array(red['points']), data['train']
first = next(q for q in red['stations'] if q['name'] == 'Centro Financiero')
k0, k1 = (np.hypot(*(p[:, :2]-(q['x'], q['z'])).T).argmin() for q in (first, stop))
part = p[k0:k1+1]
size_ = np.hypot(*np.diff(part[:, :2], axis=0).T)
outside = (part[1:, 0] > train['open_from']) & (part[1:, 0] < train['open_to'])
names = [q['name'] for q in red['stations']]
halts = len(names)-1-names.index('Centro Financiero')
ride = (size_/1000/np.where(outside, train['open'], train['town'])*60).sum()+halts*train['stop']
told = stop['minutes']-first['minutes']
check(25 <= ride <= 40 and abs(ride-told) < 1, f'{ride:.1f} minutes on Línea 1 for {size_.sum()/1000:.1f} km and {halts} stops (the data says {told:.1f})')
open_ = way[(way[:, 0] > -6000) & (way[:, 0] < 21000)]
few = [q['name'] for q in red['stations'] if -8000 < q['x'] < 15000]
sight = np.array([line_distance(x_, z_, red['points']) for x_, z_ in open_[::5, :2]])
check(len(few) <= 3 and (sight < 800).mean() > .8 and red['viaduct']['start'][0] <= -8600, f'in the open it stops at {few}, and runs on its viaduct {sight.min():.0f} to {sight.max():.0f} m from the road')

# ---- What one sees on the way, in this order.
print('The order of the land')
along_ = np.arange(0, steps.sum(), 50)
dense = np.stack([np.interp(along_, np.append(0, steps.cumsum()), way[:, k]) for k in (0, 1)], 1)
order = ['ciudad', 'tierra_vacia', 'puerto_y_aeropuerto', 'llanos', 'afueras', 'industria', 'vieja_las_flores']


def part_at(x_, z_):
    """The part that the borders in the data give a point of the road, or None in the open."""
    for name, areas in (('ciudad', ('city', 'central')), ('puerto_y_aeropuerto', ('southeast', 'port')), ('industria', ('industrial',)), ('afueras', ('afueras',)), ('vieja_las_flores', ('vieja_las_flores',))):
        if any(in_(k, x_, z_) for k in areas):
            return name


marks = [part_at(*q) for q in dense]
first_ = {name: marks.index(name) for name in order if name in marks}
last_ = {name: len(marks)-1-marks[::-1].index(name) for name in first_}
found = len(first_) == 5
check(found and sorted(first_.values()) == [first_[k] for k in order if k in first_], f'the road goes through {[k for k in order if k in first_]} in this order')
length = {}
if found:
    spans = dict(first_), dict(last_)
    spans[0]['tierra_vacia'], spans[1]['tierra_vacia'] = last_['ciudad']+1, first_['puerto_y_aeropuerto']-1
    spans[0]['llanos'], spans[1]['llanos'] = last_['puerto_y_aeropuerto']+1, first_['afueras']-1
    length = {k: (spans[1][k]-spans[0][k]+1)*.05 for k in order}
    told_ = {p_['id']: p_['to_km']-p_['from_km'] for p_ in drive['parts']}
    check(list(told_) == order and all(abs(told_[k]-length[k]) < .4 for k in order), 'the parts of the drive agree: '+', '.join(f'{k} {length[k]:.1f} km' for k in order))
    steps_ = [p_['part'] for p_ in drive['points']]
    check(all(k in order for k in steps_) and [order.index(k) for k in steps_] == sorted(order.index(k) for k in steps_) and set(steps_) == set(order), 'every step of the drive has its part, in order')

    empty = dense[spans[0]['tierra_vacia']:spans[1]['tierra_vacia']+1]
    inner = empty[10:-10]  # The last 500 m at both ends belong to what lies there.
    covers = {kind_at(*(q+np.array(v))) for q in inner[::2] for v in ((0, 0), (0, -400), (0, 400), (400, -400), (-400, 400))}
    homes_ = [p_['id'] for p_ in places.values() if line_distance(p_['x'], p_['z'], inner) < 1000]+[h['x'] for h in data['houses'] if line_distance(h['x'], h['z'], inner) < 1000]
    others = [i for i, p_ in lines.items() if i not in drive['roads'] and min(line_distance(*q, p_) for q in inner[::4]) < 400]
    rows_ = [q_ for q_ in data['streets'] if line_distance(*q_['points'][0], inner) < 400]
    check(length['tierra_vacia'] >= 5 and not covers & {'urban', 'farmland', 'pasture'} and not homes_ and not others and not rows_ and not any(within(*q, d_) for q in inner for d_ in data['districts']),
          f"{length['tierra_vacia']:.1f} km of empty land: {sorted(covers)}, no district, place, house, street or other road {homes_+others}")
    grass = np.array([kind_at(*q) == 'pasture' for q in dense])
    edge = np.flatnonzero(np.diff(np.concatenate([[0], grass.astype(int), [0]])))
    best = max(zip(edge[::2], edge[1::2]), key=lambda e: e[1]-e[0])
    check((best[1]-best[0])*.05 >= 10, f'{(best[1]-best[0])*.05:.1f} km of pasture along the road in one piece, from x = {dense[best[0], 0]:.0f} to {dense[best[1]-1, 0]:.0f}')
    wide = {1: [], -1: []}
    for k in range(best[0]+20, best[1]-20, 4):
        w = dense[k+5]-dense[k-5]
        w = np.array((w[1], -w[0]))/hypot(*w)
        for s_, far_ in ((1, 1500), (-1, 350)):
            kinds_ = [kind_at(*(dense[k]+w*s_*m)) for m in range(50, far_, 50)]
            wide[s_].append(np.mean([q == 'pasture' for q in kinds_]) > .85)
    check(min(np.mean(v) for v in wide.values()) > .7, f'the grass reaches 1.5 km north of the road for {np.mean(wide[1]):.0%} of that, and 350 m south, as far as the viaduct, for {np.mean(wide[-1]):.0%}')
    near_ = [f_ for f_ in data['fields'] if line_distance(*np.mean(f_['polygon'][:-1], 0), dense[spans[0]['llanos']:spans[1]['llanos']+1]) < 300]
    check(not near_, f'no field of crops within 300 m of the road on the plains ({len(near_)})')
    bounds = np.linspace(spans[0]['afueras'], spans[1]['afueras'], 4).astype(int)
    built = [np.mean([kind_at(*(dense[k]+(0, v))) == 'urban' for k in range(a_, b_) for v in range(-700, 701, 50)]) for a_, b_ in zip(bounds, bounds[1:])]
    check(2.5 <= length['afueras'] <= 4 and built[0] < .25 and built[0] < built[1] < built[2], f"{length['afueras']:.1f} km of outskirts that grow: {', '.join(f'{v:.0%}' for v in built)} of the ground is built on")
check(len(data['pastures']) > 30 and len(data['herds']) > 50 and len(data['corrals']) > 10 and len(data['water_tanks']) > 30 and len(data['fences']) > 60 and all(in_('llanos', h['x'], h['z']) for h in data['herds']),
      f"{len(data['pastures'])} fenced pastures of {np.mean([p_['area_km2'] for p_ in data['pastures']]):.1f} km2, {len(data['herds'])} herds, {len(data['corrals'])} corrals and {len(data['water_tanks'])} tanks")
bank = [kind_at(q[0], q[1]+v) for q in main if 5000 < q[0] < 14500 and q[1] > -6000 for v in (-400, 400, 800)]
check(np.mean([k == 'farmland' for k in bank]) > .75, f"crops stay along the river: {np.mean([k == 'farmland' for k in bank]):.0%} of the ground 400 m north, 400 m and 800 m south of it")

axis = np.array(lines['corredor_logistico'])
zone = sectors['zona_industrial_del_puerto']
check(area(zone['polygon']) <= 4 and zone['district'] == 'port' and all(within(*q, by_id['port']) for q in zone['polygon']) and min(line_distance(port['x'], port['z'], zone['polygon']), 9e9) < 800,
      f"the industrial zone at the port has {area(zone['polygon']):.1f} km2, {line_distance(port['x'], port['z'], zone['polygon']):.0f} m from the port")
works = [p_['id'] for p_ in places.values() if p_['kind'] == 'industry' and line_distance(p_['x'], p_['z'], axis) < 3000 and not in_('zona_industrial_del_puerto', p_['x'], p_['z'])]
works += [q['id'] for q in [by_id['industrial']]+[q for q in data['sectors'] if q['what'] == 'industry' and q['id'] != zone['id']] for r_ in (q.get('polygons') or [q['polygon']]) if min(line_distance(*v, axis) for v in r_) < 3000]
open_land = [kind_at(x_+v, z_) for x_, z_, _ in axis[::3] for v in (-1000, -700, -400, 400, 700, 1000) if not in_('zona_industrial_del_puerto', x_+v, z_) and z_ < -700]
check(not works and np.mean([k == 'urban' for k in open_land]) < .15, f"no other industry within 3 km of the road from the airport to the port {works}, and {np.mean([k == 'urban' for k in open_land]):.0%} of the ground beside it is built on")
big_ = by_id['industrial']
ids = {p_['id'] for p_ in places.values() if p_['district'] == 'industrial'}
plant = np.array(big_['polygons'][0])
check({'electra_battery_factory', 'zona_franca', 'neighborhoods_near_factories'} <= ids and 0 < old['x']-plant[:, 0].max() < 4000 and plant[:, 1].mean() < -7000 and not inside(x+93, z+93, plant) and plant[:, 0].max() < x,
      f"the large industrial centre has {big_['area_km2']} km2, ends {old['x']-plant[:, 0].max():.0f} m west of the old town and lies outside the scene")
outer = np.array(lines['autopista_exterior'])
end = outer[-1]
street_ = min((line_distance(end[0], end[1], p_), i) for i, p_ in lines.items() if i != 'autopista_exterior')
rio_x = main[np.abs(main[:, 1]-end[1]).argmin(), 0]
check(not any(meets(outer, r_['points']) for r_ in data['rivers']) and not any(b_['road'] == 'autopista_exterior' for b_ in data['bridges']) and outer[:, 0].max() < rio_x, 'the Circunvalación Exterior does not cross the river')
check(street_[0] < 20 and end[1] < z-1000 and end[0] < rio_x and hypot(end[0]-x, end[1]-z) < 3000, f'it ends at ({end[0]:.0f}, {end[1]:.0f}), on {street_[1]}, {rio_x-end[0]:.0f} m west of the river and {z-end[1]:.0f} m north of the scene')
for name_ in ('north', 'northeast', 'pacific'):
    shared = np.array([q for q in by_id['central']['polygons'][0] if line_distance(*q, by_id[name_]['polygons'][0]) < 5])
    green = np.mean([kind_at(*q) in ('forest', 'scrub', 'swamp') for q in shared])
    check(len(shared) > 20 and green > .7, f'green land between the centre and {name_}: {green:.0%} of their border')

check(len(data['fields']) > 300 and len({f['crop'] for f in data['fields']}) >= 5 and len(data['canals']) > 10 and len(data['tree_rows']) > 50, f"{len(data['fields'])} fields of {len({f['crop'] for f in data['fields']})} crops, {len(data['canals'])} canals and {len(data['tree_rows'])} rows of trees")
centre = np.array((x+150, z+300))
around = {}
for name, v in dict(north=(.1, -1), south=(0, 1), southeast=(.6, .8)).items():
    kinds_ = [kind_at(*(centre+np.array(v)*m)) for m in range(0, 3500, 20)]
    last = max(k for k, q in enumerate(kinds_) if q == 'urban')
    around[name] = np.mean([q == 'farmland' for q in kinds_[last+1:last+26]])
check(min(around.values()) > .7, 'fields begin at the last houses of Vieja Las Flores: '+', '.join(f'{k} {v:.0%}' for k, v in around.items()))
check(main[:, 0].argmax() < len(main)*.75 and main[np.abs(main[:, 1]+7400).argmin(), 0] > 20000 and 0 < main[-1, 0] < 4000, 'the river comes from the Andes in the east, past Vieja Las Flores, to a delta just east of the port')
big = [str(q.name) for q in [*folder.glob('*'), *folder.glob('scenes/*')] if q.is_file() and q.stat().st_size >= 8e6]
check(not big, f'every file is smaller than 8 MB {big}')
size_ = Image.open(folder/'map.png').size
check(size_[0] >= 4800 and size_[0] > size_[1], f'the picture is {size_[0]} x {size_[1]}')

print(f'\n{len(failed)} failed' if failed else '\nEverything is right.')
sys.exit(bool(failed))
