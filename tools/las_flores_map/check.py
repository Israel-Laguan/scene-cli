"""Check the map against the brief. Reads only map.json, height.png and ground.png. Ends with an error if anything is wrong.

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
MOST = dict(highway=.12, artery=.12, road=.14, street=.12, mountain=.18)
ON_WATER = {'rio_grande_dam', 'san_miguel_dam', 'rio_de_las_flores', 'isla_de_oro'}
WILD = {'forest_and_swamps', 'rio_de_las_flores'}  # Nature, in no district.
failed = []


def check(ok, text):
    print('ok  ' if ok else 'FAIL', text)
    if not ok:
        failed.append(text)


def at(x, z):
    """Height of the ground, between the four nearest pixels."""
    c = np.clip((np.asarray(x, float)-F['x0'])/STEP-.5, 0, height.shape[1]-1.001)
    r = np.clip((np.asarray(z, float)-F['z0'])/STEP-.5, 0, height.shape[0]-1.001)
    i, j = r.astype(int), c.astype(int)
    u, v = r-i, c-j
    return (height[i, j]*(1-v)+height[i, j+1]*v)*(1-u)+(height[i+1, j]*(1-v)+height[i+1, j+1]*v)*u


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
    part = ground[rows, cols]
    return np.isin(part, [data['ground']['kinds'].index(k) for k in kinds]).mean()


# ---- Fixed.
print('The four sides, and what lies where')
everything = np.s_[:]
km = 1000//STEP
check(height[:km].mean() > 1500 and 1500 <= np.percentile(height[:20], 5) and height[:20].max() <= 3000, f'Andes in the north: the first 200 m are {np.percentile(height[:20], 5):.0f} to {height[:20].max():.0f} m high (5% are lower, in the valleys)')
check(share(np.s_[6*km:20*km], np.s_[:3*km], 'forest', 'swamp') > .6, f"forest in the west: {share(np.s_[6*km:20*km], np.s_[:3*km], 'forest', 'swamp'):.0%} of the strip is forest or swamp")
check(share(np.s_[6*km:20*km], np.s_[-3*km:], 'desert') > .6, f"desert in the east: {share(np.s_[6*km:20*km], np.s_[-3*km:], 'desert'):.0%} of the strip")
check(share(np.s_[-3*km:], everything, 'ocean') > .85 and height[-5:].mean() < -50, f"ocean in the south: {share(np.s_[-3*km:], everything, 'ocean'):.0%} of the last 3 km, and the south edge is {height[-5:].mean():.0f} m")
wtc, old, port, airport = (places[k] for k in ('world_trade_center', 'old_las_flores', 'puerto_de_las_flores', 'aeropuerto_internacional_de_las_flores'))
city = next(d for d in data['districts'] if d['id'] == 'city')
cx = np.array(city['polygons'][0])[:, 0]
check(wtc['x'] <= -1000 and cx.max() <= -1000, f"city centre at x = {wtc['x']}, and its whole district west of x = {cx.max():.0f}")
ox = np.array(data['sectors'][0]['polygon'])[:, 0]
check(old['x'] >= 1000 and ox.min() >= 1000, f"Old Las Flores at x = {old['x']}, and all of it east of x = {ox.min():.0f}")
between = {d['id'] for x in range(-900, 2400, 100) for d in data['districts'] if within(x, -5000, d)}
check({'central', 'industrial'} <= between, f'districts between the two centres: {sorted(between)}')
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
    check(abs(area(s['polygon'])/s['lore_km2']-1) <= .25, f"sector {s['id']}: {area(s['polygon']):.1f} km2, lore {s['lore_km2']}")

# ---- Places.
print('Places')
check(len(places) == len(data['places']) == 75, f'{len(places)} places')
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
check(line_distance(farm['x'], farm['z'], main) < 1000 and (farm['z']-old['z']) < 0, 'the valley lies on the river, above Old Las Flores')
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
    for u in data['tunnels']:
        if u['road'] == r['id']:
            a, b = u['points']
            far &= ~((line[:, 1] > min(a[1], b[1])-40) & (line[:, 1] < max(a[1], b[1])+40))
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
apart = [line_distance(x, z, red['points']) for x, z, _ in naciones if -6500 < z < -1450]
check(max(apart) < 40, f'Línea 1 follows Avenida de las Naciones from z = -6500 to -1450 (at most {max(apart):.0f} m apart)')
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
    wild = p.get('kind') == 'nature' or s['place'] in ('rio_grande_dam',)
    check(s.get('kit') in ((None,) if wild else ('vieja', 'nueva')), f"{s['id']}: kit {s.get('kit')}")
boxes = [(s['id'], *s['origin'], *np.add(s['origin'], s['size'])) for s in data['scenes']]
over = [(a[0], b[0]) for i, a in enumerate(boxes) for b in boxes[:i] if a[1] < b[3] and b[1] < a[3] and a[2] < b[4] and b[2] < a[4]]
check(not over, f'no scene overlaps another {over}')

# The scene that exists, with the numbers of its stage.
s = next(s for s in data['scenes'] if s['id'] == 'terminal_vieja_las_flores')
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
flat = at(x+u, z+v)
check(np.ptp(flat) < 1 and abs(flat.mean()-s['height']) < .5, f"its ground varies by {np.ptp(flat):.2f} m, at {s['height']} m")
across = x+np.arange(33, size, 20)
foot, top = at(across, np.full(len(across), z-15.))-s['height'], at(across, np.full(len(across), z-150.))-s['height']
check(abs(foot).max() < 2 and at(x+93, z-35)-s['height'] > .3 and top.min() > 30 and 40 <= at(x+93, z-150)-s['height'] <= 52, f"the hill begins 20 m north of it, and 150 m north of it is {at(x+93, z-150)-s['height']:.0f} m above it ({top.min():.0f} m at the sides)")
k = np.hypot(*(main[:, :2]-(x+93, z+93)).T).argmin()
check(flat.min() > main[k, 2]+2, f'it stands {flat.min()-main[k, 2]:.1f} m above the river, which is {hypot(*(main[k, :2]-(x+93, z+93))):.0f} m from its middle')
check(not any(hypot(h['x']+2400, h['z']+1800) < 600 for h in data['hills']) and not data['tunnels'], 'no hill and no tunnel at Mercado Central')

print(f'\n{len(failed)} failed' if failed else '\nEverything is right.')
sys.exit(bool(failed))
