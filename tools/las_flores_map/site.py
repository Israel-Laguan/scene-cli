"""Tell a scene builder what is at a place of the map, and write the terrain around it.

    target/venv/bin/python tools/las_flores_map/site.py mercado_central
    target/venv/bin/python tools/las_flores_map/site.py bahia --size 800 --step 10 --out target/bahia.json

The place is the id of a place or of a scene, or a point as x,z. Of a scene it looks from the middle, and the grid starts at its north-west corner and has its size.
"""
import argparse
import json
from math import atan2, cos, degrees, hypot, radians, sin
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).parent
WAYS = ('north', 'northeast', 'east', 'southeast', 'south', 'southwest', 'west', 'northwest')
EYE, TALL = 1.7, 12  # Metres above the ground: who looks, and the top of what is looked at.


class Map:
    def __init__(self, folder=HERE):
        self.data = json.loads((folder/'map.json').read_text())
        h = self.data['height']
        self.step, self.x0, self.z0 = h['step'], self.data['frame']['x0'], self.data['frame']['z0']
        self.grid = np.array(Image.open(folder/h['file'])).astype(float)*h['unit']+h['lowest']
        # The finer ground of the scenes. Near a scene, heights come from there.
        self.patches = []
        for s in self.data['scenes']:
            t = s['terrain']
            self.patches.append((t, np.array(Image.open(folder/t['file'])).astype(float)*t['unit']+t['lowest']))
        self.cover = np.array(Image.open(folder/self.data['ground']['file']))

    def height(self, x, z):
        x, z = np.asarray(x, float), np.asarray(z, float)
        out = between(self.grid, (x-self.x0)/self.step-.5, (z-self.z0)/self.step-.5)
        for t, grid in self.patches:
            c, r = (x-t['x0'])/t['step']-.5, (z-t['z0'])/t['step']-.5
            here = (c >= 0) & (r >= 0) & (c <= t['columns']-1) & (r <= t['rows']-1)
            if here.any():
                out = np.where(here, between(grid, c, r), out)
        return out

    def fine(self, x, z):
        """The file with the finer ground at a point, if there is one."""
        return next((t for t, _ in self.patches if 0 <= x-t['x0'] <= t['columns']*t['step'] and 0 <= z-t['z0'] <= t['rows']*t['step']), None)

    def ground(self, x, z):
        j = np.clip((np.asarray(x)-self.x0)//self.step, 0, self.grid.shape[1]-1).astype(int)
        i = np.clip((np.asarray(z)-self.z0)//self.step, 0, self.grid.shape[0]-1).astype(int)
        return np.array(self.data['ground']['kinds'])[self.cover[i, j]]

    def inside(self, x, z, ring):
        a = np.array(ring)
        b = np.roll(a, -1, 0)
        with np.errstate(divide='ignore', invalid='ignore'):
            hit = ((a[:, 1] > z) != (b[:, 1] > z)) & (x < (b[:, 0]-a[:, 0])*(z-a[:, 1])/(b[:, 1]-a[:, 1])+a[:, 0])
        return hit.sum() % 2 == 1

    def district(self, x, z):
        for d in self.data['districts']:
            if any(self.inside(x, z, p) for p in d['polygons']) and not any(self.inside(x, z, p) for p in d['holes']):
                return d


def between(g, c, r):
    """Values of a grid between its pixels."""
    c, r = np.clip(c, 0, g.shape[1]-1.001), np.clip(r, 0, g.shape[0]-1.001)
    i, j = r.astype(int), c.astype(int)
    u, v = r-i, c-j
    return (g[i, j]*(1-v)+g[i, j+1]*v)*(1-u)+(g[i+1, j]*(1-v)+g[i+1, j+1]*v)*u


def bearing(dx, dz):
    return degrees(atan2(dx, -dz)) % 360


def way(angle):
    return WAYS[round(angle/45) % 8]


def nearest(x, z, points):
    """The nearest point of a line to (x, z): distance, direction and the point."""
    p = np.array([q[:2] for q in points], float)
    d = np.diff(p, axis=0)
    t = np.clip(((np.array((x, z))-p[:-1])*d).sum(1)/np.maximum((d*d).sum(1), 1e-9), 0, 1)
    q = p[:-1]+t[:, None]*d
    k = np.hypot(*(q-(x, z)).T).argmin()
    return hypot(*(q[k]-(x, z))), way(bearing(*(q[k]-(x, z)))), q[k]


def view(m, x, z):
    """For each of the four sides: the skyline, what covers the land in sight, and the places in sight."""
    eye = max(float(m.height(x, z)), 0)+EYE
    far = np.arange(30, 40000, 20.)
    frame = m.data['frame']
    out = {}
    for side, middle in (('north', 0), ('east', 90), ('south', 180), ('west', 270)):
        sky, seen = (-90, 0, 0, ''), {}
        for a in range(middle-42, middle+43, 6):
            px, pz = x+far*sin(radians(a)), z-far*cos(radians(a))
            ok = (px > frame['x0']) & (px < frame['x1']) & (pz > frame['z0']) & (pz < frame['z1'])
            h = np.maximum(m.height(px[ok], pz[ok]), 0)
            if not len(h):
                continue
            angle = np.degrees(np.arctan2(h-eye, far[ok]))
            k = angle.argmax()
            covers = m.ground(px[ok], pz[ok])
            sky = max(sky, (angle[k], far[ok][k], h[k], covers[k]))
            for name in covers[angle >= np.maximum.accumulate(angle)-1e-9]:
                seen[name] = seen.get(name, 0)+1
        names = []
        for p in m.data['places']:
            dx, dz = p['x']-x, p['z']-z
            d = hypot(dx, dz)
            if d < 60 or abs((bearing(dx, dz)-middle+180) % 360-180) > 45:
                continue
            t = np.arange(20, d-30, 20)/d
            line = np.maximum(m.height(x+dx*t, z+dz*t), 0)
            if (line <= eye+(p['height']+TALL-eye)*t).all():
                names.append((d, p['name_es']))
        out[side] = sky, sorted(seen, key=seen.get, reverse=True)[:4], sorted(names)
    return out


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('place')
    ask.add_argument('--out', type=Path, help='write the terrain around the place to this JSON file')
    ask.add_argument('--size', type=float, help='metres for each side of the grid (400, or the size of the scene)')
    ask.add_argument('--step', type=float, default=10, help='metres between two points of the grid')
    a = ask.parse_args()
    m = Map()
    places = {p['id']: p for p in m.data['places']}
    scene = next((s for s in m.data['scenes'] if s['id'] == a.place), None)
    place = places.get(scene['place'] if scene else a.place)
    if scene:
        x, z = (o+s/2 for o, s in zip(scene['origin'], scene['size']))  # Its middle.
    elif place:
        x, z = place['x'], place['z']
    else:
        try:
            x, z = map(float, a.place.split(','))
        except ValueError:
            ask.error(f'no place or scene {a.place!r}. Places: {", ".join(places)}. Scenes: {", ".join(s["id"] for s in m.data["scenes"])}.')
    h = float(m.height(x, z))
    gx, gz = (float(m.height(x+20, z)-m.height(x-20, z))/40, float(m.height(x, z+20)-m.height(x, z-20))/40)
    d = m.district(x, z)
    if place and not scene:
        print(f"{place['name_es']} ({place['id']}), {place['kind']}, front to the {place['front']}")
    if scene:
        print(f"{scene['name']} (scene {scene['id']}, kit {scene.get('kit', 'none')}): corner {scene['origin']}, size {scene['size']} m. {scene['why']}")
    print(f'Position    x {x:g}, z {z:g}, height {h:.1f} m')
    steep = hypot(gx, gz)
    print(f'Slope       {steep:.1%}'+(f', falls to the {way(bearing(-gx, -gz))}' if steep > .005 else ', flat'))
    print(f"District    {d['name_es']+' ('+d['id']+')' if d else 'none, open land'}")
    field = next((f for f in m.data['fields'] if m.inside(x, z, f['polygon'])), None)
    print(f'Ground      {m.ground(x, z)}'+(f", in a field of {field['crop']}" if field and m.ground(x, z) == 'farmland' else ''))
    fine = m.fine(x, z)
    print(f"Terrain     {fine['file']+', '+str(fine['step']) if fine else m.data['height']['file']+', '+str(m.step)} m for a pixel")

    water = []
    for r in m.data['rivers']:
        far, where, q = nearest(x, z, r['points'])
        k = np.hypot(*(np.array(r['points'])[:, :2]-q).T).argmin()
        water.append((far, where, f"{r['name']}, water at {r['points'][k][2]:.1f} m, {r['points'][k][3]:.0f} m wide"))
    water += [(0, 'here', f"{lake['name']}, water at {lake['level']} m") if m.inside(x, z, lake['polygon']) else (*nearest(x, z, lake['polygon'])[:2], f"{lake['name']}, water at {lake['level']} m") for lake in m.data['lakes']]
    shores = [nearest(x, z, m.data['coast'])]+[nearest(x, z, i['polygon']) for i in m.data['islands']]
    water += [(*min(shores, key=lambda s: s[0])[:2], 'the ocean')]
    for far, where, text in sorted(water)[:2]:
        print(f'Water       {far:.0f} m {where}: {text}')
    for far, where, r in sorted(((*nearest(x, z, r['points'])[:2], r) for r in m.data['roads']), key=lambda v: v[0])[:3]:
        print(f"Road        {far:.0f} m {where}: {r['name']} ({r['kind']}, {r['width']} m wide)")
    stops = sorted((hypot(s['x']-x, s['z']-z), way(bearing(s['x']-x, s['z']-z)), s['name'], k['name']) for k in m.data['metro']+m.data['rail'] for s in k['stations'])
    print('Station     {:.0f} m {}: {} ({})'.format(*stops[0]))
    for d in m.data['drives']:
        p = min(d['points'], key=lambda p: hypot(p['x']-x, p['z']-z))
        if hypot(p['x']-x, p['z']-z) < 600:
            print(f"Drive       {p['minutes']:.0f} of {d['minutes']:.0f} minutes on the way '{d['name']}', km {p['km']:g}")
    for side, (sky, covers, names) in view(m, x, z).items():
        print(f"{side.title():12}skyline {sky[0]:.1f} degrees up, {sky[1]/1000:.1f} km away, {sky[2]:.0f} m high, {sky[3]}. In sight: {', '.join(covers)}")
        if names:
            print(' '*12+', '.join(f'{t} {far/1000:.1f} km' for far, t in names[:6])+(f' and {len(names)-6} more' if len(names) > 6 else ''))
    print('Only the terrain hides things here, not houses or trees.')

    if a.out:
        if scene and not a.size:
            left, top, wide, deep = *scene['origin'], *scene['size']
        else:
            wide = deep = a.size or 400
            left, top = x-wide/2, z-deep/2
        xs, zs = np.arange(0, wide+.01, a.step), np.arange(0, deep+.01, a.step)
        px, pz = np.meshgrid(left+xs, top+zs)
        heights = m.height(px, pz)
        a.out.parent.mkdir(parents=True, exist_ok=True)
        a.out.write_text(json.dumps(dict(place=a.place, origin=[left, top], step=a.step, columns=len(xs), rows=len(zs), base=round(h, 2), note='heights[row][column] is the height above sea at x = origin[0] + column * step, z = origin[1] + row * step. Take base away to have the place at y = 0.',
                                         heights=heights.round(2).tolist(), ground=m.ground(px, pz).tolist())))
        print(f'Wrote {a.out}: {len(xs)} x {len(zs)} points, {heights.min():.1f} to {heights.max():.1f} m')


if __name__ == '__main__':
    main()
