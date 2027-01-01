"""Propose a neighbourhood of Las Flores and write it as a USD stage.

From the repository root, after assets.py:
    python tools/usd_city/city.py target/usd_city_stage

    city.usda    the place: one PointInstancer for the kit, and the ground and hills
    day.usda     city.usda with sun, sky and cameras
    night.usda   city.usda with street lamps, shop light, the moon and the same cameras

This is Vieja Las Flores, the old town in the east of the map in tools/las_flores_map. An avenue runs north to south with the raised
metro over its middle, and Linea 1 ends here. The street market is next to it, with a street free of cars and a square in front.
Houses climb the first hill in the north. X is east, Z is south, and everything stands on the 3 m grid of the kit.
"""
from collections import Counter
import json
from math import cos, pi, sin
from pathlib import Path
import random
import sys

import numpy as np
from PIL import Image
from pxr import Gf, Sdf, Usd, UsdGeom, UsdLux, UsdShade, Vt

G, UP = 3, .15
SOUTH, EAST, NORTH, WEST = 0, pi/2, pi, -pi/2  # Which way a front looks.
STEP = {SOUTH: (0, 1), NORTH: (0, -1), EAST: (1, 0), WEST: (-1, 0)}
STREET, AVENUE, WIDE, DEEP = 6, 18, 30, 24
PAINTS = ('turquoise', 'rose', 'ochre', 'lime', 'sky')
MARKET, SQUARE = (1, 2), (1, 3)
STATION = (93, 105, 117, 129)  # The piers of the metro that carry the station.


class City:
    def __init__(self, known, seed=2077):
        self.known, self.rng = known, random.Random(seed)
        self.placed, self.lamps, self.shops, self.windows = [], [], [], []

    def put(self, name, x, y, z, turn=0, paint='turquoise', lod=0, scale=1):
        if paint not in self.known[name]['paints']:
            paint = 'turquoise'
        lod = min(lod, self.known[name]['lods'][0]-1)
        self.placed.append(((name, lod, paint if lod == 0 else 'turquoise'), (x, y, z), turn, scale))
        if name in ('wall-window', 'wall-balcony') and y > 1:
            self.windows.append((name, (x, y, z), turn))


def lots(rng, length):
    """Cut a street front of `length` modules into plots of 1 to 3."""
    out = []
    while sum(out) < length:
        out.append(min(rng.choice((1, 2, 2, 2, 3)), length-sum(out)))
    return out


def plan(rng, nx, nz):
    """Plots around an open yard: for every cell which plot it belongs to, and the floors, paint and roof of each plot."""
    cell = {}
    plots = []

    def plot(cells, low, high):
        plots.append(dict(floors=rng.choice(range(low, high+1)), paint=rng.choice(PAINTS), parapet=rng.random() < .55, tank=rng.random() < .7))
        for c in cells:
            cell[c] = len(plots)-1
    for x, z in ((0, 0), (nx-2, 0), (0, nz-2), (nx-2, nz-2)):
        plot([(x+i, z+j) for i in (0, 1) for j in (0, 1)], 3, 5)
    for z in (0, nz-2):
        x = 2
        for w in lots(rng, nx-4):
            plot([(x+i, z+j) for i in range(w) for j in (0, 1)], 1, 4)
            x += w
    for x in (0, nx-2):
        z = 2
        for w in lots(rng, nz-4):
            plot([(x+j, z+i) for i in range(w) for j in (0, 1)], 1, 4)
            z += w
    for i in range(1, len(plots)):
        if plots[i]['paint'] == plots[i-1]['paint']:
            plots[i]['paint'] = PAINTS[(PAINTS.index(plots[i]['paint'])+1+i % 3) % len(PAINTS)]
    return cell, plots


def buildings(city, x0, z0, nx, nz, signs=False):
    """A block of houses. (x0, z0) is its north-west corner."""
    rng = city.rng
    cell, plots = plan(rng, nx, nz)
    floors = lambda c: plots[cell[c]]['floors'] if c in cell else 0
    turn_of_corner = {(nx-1, nz-1): SOUTH, (nx-1, 0): EAST, (0, 0): NORTH, (0, nz-1): WEST}
    doors, signed, tanks = set(), set(), set()
    for (i, j), k in cell.items():
        p = plots[k]
        x, z, h = x0+(i+.5)*G, z0+(j+.5)*G, p['floors']
        corner = turn_of_corner.get((i, j))
        put = lambda name, *at, **more: city.put(name, *at, paint=p['paint'], **more)
        if corner is not None:
            for f in range(h):
                put('corner-upper' if f else 'corner-ground', x, UP+f*G, z, corner)
            put('roof-corner', x, UP+h*G, z, corner)
            put('roof', x, UP, z)
            if p['parapet']:
                put('parapet-corner', x, UP+h*G, z, corner)
        else:
            put('roof', x, UP+h*G, z)
        for turn, (dx, dz) in STEP.items():
            near = (i+dx, j+dz)
            outside = not (0 <= near[0] < nx and 0 <= near[1] < nz)
            wx, wz = x+dx*G/2, z+dz*G/2
            if outside and corner is not None:
                continue
            for f in range(floors(near), h):
                y = UP+f*G
                if not outside:
                    if near in cell or rng.random() < .7:
                        city.put('wall-side', wx, y, wz, turn, lod=1)
                    else:
                        put('wall-window', wx, y, wz, turn)
                elif f:
                    put(rng.choice(('wall-window', 'wall-window', 'wall-balcony')), wx, y, wz, turn)
                elif (k, turn) not in doors:
                    doors.add((k, turn))
                    put('street-door', wx, y, wz, turn)
                else:
                    kind = rng.choice(('shop-open', 'shop-open', 'shop-shutter', 'shop-shutter', 'shop-grille'))
                    put(kind, wx, y, wz, turn)
                    if kind == 'shop-open':
                        # A back wall and a floor, because people can see in.
                        city.put('wall-side', x-dx*G/2, UP, z-dz*G/2, turn, lod=1)
                        put('roof', x, UP, z)
                        city.shops.append((x, 2.3, z))
            if outside:
                if p['parapet']:
                    put('parapet', wx, UP+h*G, wz, turn)
                elif rng.random() < .8:
                    city.put('rebar-column', wx-dx*.25+dz*1.3, UP+h*G, wz-dz*.25+dx*1.3, rng.random()*6, lod=1)
                if signs and h > 1 and k not in signed and rng.random() < .22:
                    signed.add(k)
                    city.put('sign', wx+dz*1.2, UP+G, wz+dx*1.2, turn)
        if p['tank'] and k not in tanks and corner is None:
            tanks.add(k)
            city.put('water-tank', x+rng.uniform(-.5, .5), UP+h*G, z+rng.uniform(-.5, .5), rng.choice(list(STEP)), lod=1)
    # The yard: bare cement and a tree or two.
    for i in range(2, nx-2):
        for j in range(2, nz-2):
            city.put('roof', x0+(i+.5)*G, UP, z0+(j+.5)*G)
    for _ in range(2):
        city.put('ficus', x0+rng.uniform(9, nx*G-9), UP, z0+rng.uniform(9, nz*G-9), rng.random()*6, lod=1, scale=rng.uniform(.7, 1))


def sidewalks(city, x0, z0, nx, nz, trees=.25):
    """A ring of sidewalk around a block, with lamps and trees."""
    rng = city.rng
    for i in range(nx):
        x = x0+(i+.5)*G
        city.put('sidewalk', x, 0, z0+nz*G+1.5, SOUTH)
        city.put('sidewalk', x, 0, z0-1.5, NORTH)
        for z, turn, s in ((z0+nz*G+2.5, SOUTH, 1), (z0-2.5, NORTH, -1)):
            if i % 5 == 2:
                city.put('street-lamp', x, UP, z, turn+pi)
                city.lamps.append((x, 6.1, z+s*1.6))
            elif rng.random() < trees and not (s > 0 and i in (0, 4, 8, 9)):  # There are poles at those.
                city.put('ficus', x, UP, z-s*.3, rng.random()*6, scale=rng.uniform(.75, 1))
    for j in range(nz):
        z = z0+(j+.5)*G
        city.put('sidewalk', x0+nx*G+1.5, 0, z, EAST)
        city.put('sidewalk', x0-1.5, 0, z, WEST)
    for x, z, turn in ((nx*G+1.5, nz*G+1.5, SOUTH), (nx*G+1.5, -1.5, EAST), (-1.5, -1.5, NORTH), (-1.5, nz*G+1.5, WEST)):
        city.put('sidewalk-corner', x0+x, 0, z0+z, turn)


def market(city, x0, z0, nx, nz):
    """The market of the old town: a hall of steel bays over rows of tiled counters."""
    rng = city.rng
    for i in range(nx):
        for j in range(nz):
            city.put('roof', x0+(i+.5)*G, UP, z0+(j+.5)*G)
    for i in range(nx//2):
        for j in range(nz):
            city.put('market-roof', x0+(2*i+1)*G, UP, z0+(j+.5)*G, lod=0 if j >= nz-3 else 1)
    for i in range(nx//2):
        for j in range(1, nz-1):
            if j == nz//2:
                continue
            x, z = x0+(2*i+1)*G, z0+(j+.5)*G
            city.put('market-counter', x-.45, UP, z, WEST)
            city.put('market-counter', x+.45, UP, z, EAST)
    for i in range(nx//2):
        if i != nx//4:
            city.put('market-stall', x0+(2*i+1)*G, UP, z0+nz*G-1.2, SOUTH)
    city.lamps += [(x0+(2*i+1)*G, 4.2, z0+(j+.5)*G) for i in range(0, nx//2, 2) for j in (1, 4, 6)]


def square(city, x0, z0, nx, nz):
    """The square in front of the market: energy floors in the middle, trees around, stalls on the side of the hall."""
    rng = city.rng
    for i in range(nx):
        for j in range(nz):
            x, z = x0+(i+.5)*G, z0+(j+.5)*G
            if 2 <= i < nx-2 and 3 <= j < nz-2 and (i+j) % 2 == 0:
                city.put('plaza-energy', x, 0, z, rng.choice(list(STEP)))
            else:
                city.put('roof', x, UP, z)
    for i in range(nx):
        if i not in (nx//2-1, nx//2):
            city.put('market-stall', x0+(i+.5)*G, UP, z0+1.4, NORTH if i % 2 else SOUTH)
    for i in range(0, nx, 2):
        city.put('ficus', x0+(i+.9)*G, UP, z0+nz*G-1.6, rng.random()*6, scale=rng.uniform(.95, 1.15))
    for j in range(3, nz-1, 2):
        for x in (x0+1.5, x0+nx*G-1.5):
            city.put('ficus', x, UP, z0+(j+.2)*G, rng.random()*6, scale=rng.uniform(.95, 1.15))
    for x, z in ((6, 9), (24, 9), (6, 18), (24, 18)):
        city.put('street-lamp', x0+x, UP, z0+z, SOUTH)
        city.lamps.append((x0+x, 6.1, z0+z+1.6))


def terrace(x, z):
    """How high the hill is behind the city."""
    away = max(0, -z-14)
    rise = 1-np.exp(-away/85)
    return float(rise*(44+11*sin(x/37+1)+7*sin(x/17+z/29)))


def station(city, x):
    """Terminal Vieja Las Flores of Linea 1: four pieces of platform over the avenue, between the market and its square."""
    first, last = STATION[0]-6, STATION[-1]+6
    middle = (first+last)/2
    for z in STATION:
        city.put('metro-platform', x, 0, z, EAST)
        city.put('metro-platform-roof', x, 0, z, EAST)
        city.shops += [(x+s*3.4, 12.4, z) for s in (-1, 1)]
    city.put('metro-platform-end', x, 0, first, EAST)
    city.put('metro-platform-end', x, 0, last, WEST)
    # A footbridge on each side. The stairs in the west go down to the market, and those in the east to the south.
    west, east = STATION[0]+6, STATION[-1]-6
    city.put('metro-access', x, 0, west, EAST)
    city.put('metro-access', x, 0, east, WEST)
    for z in STATION[:-1]:
        for way, bridge in ((EAST, west), (WEST, east)):
            if z+6 != bridge:
                city.put('metro-platform-side', x, 0, z+6, way)
    city.shops += [(x-10, 11.6, west), (x+10, 11.6, east)]
    for s, turn in ((-1, WEST), (1, EAST)):
        city.put('metro-name-vieja', x+s*5.56, 8.15, middle, turn)
    city.put('metro-totem', x-10.1, UP, west-20.6, SOUTH)
    city.put('metro-totem', x+10.1, UP, east+20.6, SOUTH)
    for k in range(4):
        city.put('metro-train', x, 9.16, middle+(k-1.5)*12.05, EAST)


def hill(city, x0, x1):
    rng = city.rng
    for row in range(9):
        z = -24-row*12
        x = x0-rng.uniform(0, 20)
        while x < x1:
            wide = rng.choice((1, 2, 2, 3))
            floors, paint = rng.choice((1, 1, 2, 2, 3)), rng.choice(PAINTS)
            base = round(min(terrace(x+i*G, z+3) for i in range(wide+1))*2)/2
            lod = 1 if row < 4 else 2
            for i in range(wide):
                cx = x+(i+.5)*G
                for f in range(-2, floors):
                    y = base+f*G
                    if f < 0:
                        city.put('wall-side', cx, y, z+3, SOUTH, lod=2)
                        continue
                    front = ('street-door' if i == 0 else rng.choice(('wall-window', 'shop-grille'))) if f == 0 else rng.choice(('wall-window', 'wall-window', 'wall-window', 'wall-side'))
                    # Only the full walls have other colours than turquoise.
                    city.put(front, cx, y, z+3, SOUTH, paint, lod=lod if front == 'wall-side' else 0)
                    city.put('wall-side', cx, y, z-3, NORTH, lod=2)
                for dz in (-1.5, 1.5):
                    city.put('roof', cx, base+floors*G, z+dz)
                if rng.random() < .5:
                    city.put('rebar-column', cx+1.2, base+floors*G, z+2.7, rng.random()*6, lod=2)
            for side, turn in ((x, WEST), (x+wide*G, EAST)):
                for f in range(-1, floors):
                    for dz in (-1.5, 1.5):
                        city.put('wall-side', side, base+f*G, z+dz, turn, lod=2)
            if rng.random() < .6:
                city.put('water-tank', x+1.5, base+floors*G, z-1.5, 0, lod=2)
            if rng.random() < .16:
                city.lamps.append((x+1, base+4.5, z+5))
            x += wide*G+rng.choice((.3, .3, .6, 3, 6))


def traffic(city, across, along, avenue, end_x, end_z):
    rng = city.rng
    for z in across[1:]:
        if z == across[MARKET[1]+1]:
            continue
        for lane, turn in ((-1.5, pi), (1.5, 0)):
            x = rng.uniform(0, 14)
            while x < end_x:
                if all(abs(x-c) > w/2+4 for c, w in along):
                    kind = 'mototaxi' if rng.random() < .45 else 'robotaxi'
                    city.put(kind, x, 0, z-lane, turn)
                x += rng.uniform(13, 38)
    for c, w in along:
        for middle in ((c-6, c+6) if w == AVENUE else (c,)):
            for lane, turn in ((-1.5, pi/2), (1.5, -pi/2)):
                z = rng.uniform(4, 20)
                while z < end_z:
                    if all(abs(z-a) > 7 for a in across):
                        city.put('robotaxi' if rng.random() < .7 else 'mototaxi', middle-lane, 0, z, turn)
                    z += rng.uniform(12, 34)


def make(known):
    city = City(known)
    rng = city.rng
    # Streets and blocks from west to east, and from north to south.
    along, blocks_x, x = [], [], 0
    for i in range(5):
        w = AVENUE if i == 2 else STREET
        along.append((x+w/2, w))
        x += w
        if i < 4:
            blocks_x.append(x+G)
            x += WIDE+2*G
    end_x = x
    across, blocks_z, z = [], [], 0
    for j in range(6):
        across.append(z+STREET/2)
        z += STREET
        if j < 5:
            blocks_z.append(z+G)
            z += DEEP+2*G
    end_z = z
    avenue = along[2][0]
    nx, nz = WIDE//G, DEEP//G
    for i, x in enumerate(blocks_x):
        for j, z in enumerate(blocks_z):
            sidewalks(city, x, z, nx, nz, .12 if (i, j) in (MARKET, SQUARE) else .28)
            if (i, j) == MARKET:
                market(city, x, z, nx, nz)
            elif (i, j) == SQUARE:
                square(city, x, z, nx, nz)
            else:
                buildings(city, x, z, nx, nz, signs=abs(i-1)+abs(j-2.5) < 1.6)
    # Roads. Between the market and its square there are no cars.
    for j, z in enumerate(across):
        for i, x in enumerate(blocks_x):
            quiet = (i, j) == (MARKET[0], MARKET[1]+1)
            for k in range(6):
                at = x-G+3+6*k
                if quiet:
                    for dx in (-1.5, 1.5):
                        for dz in (-1.5, 1.5):
                            city.put('plaza-energy' if k in (1, 4) and dz*dx > 0 else 'roof', at+dx, UP if not (k in (1, 4) and dz*dx > 0) else 0, z+dz)
                else:
                    city.put('road-crossing' if k in (0, 5) else 'road-straight', at, 0, z, pi*(k % 2))
            if quiet:
                for k in range(8):
                    city.put('market-stall', x+1+k*4, UP, z+(-1.3 if k % 2 else 1.3), SOUTH if k % 2 else NORTH)
    for c, w in along:
        for middle in ((c-6, c+6) if w == AVENUE else (c,)):
            for z in across:
                city.put('road-junction', middle, 0, z, rng.choice(list(STEP)))
            for z in blocks_z:
                for k in range(5):
                    city.put('road-crossing' if k in (0, 4) else 'road-straight', middle, 0, z-G+3+6*k, EAST if k % 2 else WEST)
        if w == AVENUE:
            for z in across:
                city.put('road-junction', c, 0, z, NORTH)
            for z in blocks_z:
                for k in range(10):
                    for s, turn in ((-1, WEST), (1, EAST)):
                        city.put('sidewalk', c+s*1.5, 0, z-G+1.5+3*k, turn)
                for k in (1.5, 4.5, 7.5):
                    city.put('ficus', c, UP, z-G+3*k+1.5, rng.random()*6, scale=rng.uniform(.8, 1))
    # The metro. Its piers stand between the crossings.
    z = -39
    while z < end_z+40:
        if z not in STATION:
            city.put('metro-track', avenue, 0, z, EAST)
        z += 12
    station(city, avenue)
    # Poles and cables along the streets that run east, on the north side.
    for j, z in enumerate(across):
        for i, x in enumerate(blocks_x):
            if (i, j) in ((MARKET[0], MARKET[1]+1),):
                continue
            for k in range(3):
                # The last one looks back, so that its cables do not end in the air.
                city.put('utility-pole', x+1.5+12*k+(0 if k < 2 else 2.9), UP, z-3.6, 0 if k < 2 else pi)
    traffic(city, across, along, avenue, end_x, end_z)
    for x in (blocks_x[1]+4, blocks_x[1]+9, blocks_x[1]+21):
        city.put('mototaxi', x, 0, across[2]+1.9, 0)
    hill(city, -70, end_x+70)
    return city, end_x, end_z


def ground(stage, root, end_x, end_z):
    """Dust around the blocks, and the hill."""
    xs, zs = np.arange(-260, end_x+261, 10.0), np.concatenate([np.arange(-330, 0, 8.0), np.arange(0, end_z+301, 30.0)])
    points = np.array([(x, terrace(x, z)-.12, z) for z in zs for x in xs], np.float32)
    n = len(xs)
    faces = [(j*n+i, (j+1)*n+i, (j+1)*n+i+1, j*n+i+1) for j in range(len(zs)-1) for i in range(n-1)]
    mesh = UsdGeom.Mesh.Define(stage, root.AppendChild('Ground'))
    mesh.GetPointsAttr().Set(Vt.Vec3fArray.FromNumpy(points))
    mesh.GetFaceVertexCountsAttr().Set(Vt.IntArray(len(faces), 4))
    mesh.GetFaceVertexIndicesAttr().Set(Vt.IntArray([i for f in faces for i in f]))
    mesh.GetSubdivisionSchemeAttr().Set(UsdGeom.Tokens.none)
    mesh.GetExtentAttr().Set(Vt.Vec3fArray([Gf.Vec3f(*map(float, points.min(0))), Gf.Vec3f(*map(float, points.max(0)))]))
    m = UsdShade.Material.Define(stage, root.AppendPath('Looks/Dust'))
    s = UsdShade.Shader.Define(stage, root.AppendPath('Looks/Dust/Surface'))
    s.CreateIdAttr('UsdPreviewSurface')
    s.CreateInput('diffuseColor', Sdf.ValueTypeNames.Color3f).Set(Gf.Vec3f(.33, .27, .20))
    s.CreateInput('roughness', Sdf.ValueTypeNames.Float).Set(.95)
    m.CreateSurfaceOutput().ConnectToSource(s.ConnectableAPI(), 'surface')
    UsdShade.MaterialBindingAPI.Apply(mesh.GetPrim()).Bind(m)


def new_stage(path):
    path.unlink(missing_ok=True)
    stage = Usd.Stage.CreateNew(str(path))
    UsdGeom.SetStageUpAxis(stage, UsdGeom.Tokens.y)
    UsdGeom.SetStageMetersPerUnit(stage, 1)
    return stage


def write_city(city, end_x, end_z, out):
    stage = new_stage(out/'city.usda')
    root = Sdf.Path('/LasFlores')
    stage.SetDefaultPrim(UsdGeom.Xform.Define(stage, root).GetPrim())
    stage.GetRootLayer().documentation = 'Vieja Las Flores around the last stop of Linea 1. Made by tools/usd_city/city.py from the Las Flores street kit.'
    UsdGeom.Scope.Define(stage, root.AppendChild('Looks'))
    ground(stage, root, end_x, end_z)
    kit = UsdGeom.PointInstancer.Define(stage, root.AppendChild('Kit'))
    kinds = sorted({p[0] for p in city.placed})
    for name, lod, paint in kinds:
        plain = name.replace('-', '_')
        mesh = stage.DefinePrim(kit.GetPath().AppendChild(f'{plain}_{f"lod{lod}" if lod else paint}'), 'Mesh')
        mesh.GetReferences().AddReference(f'./assets/{name}/{name}.usdc')
        mesh.GetVariantSets().GetVariantSet('lod').SetVariantSelection(f'lod{lod}' if lod else 'full')
        mesh.GetVariantSets().GetVariantSet('paint').SetVariantSelection(paint)
        kit.GetPrototypesRel().AddTarget(mesh.GetPath())
    index = {k: i for i, k in enumerate(kinds)}
    kit.GetProtoIndicesAttr().Set(Vt.IntArray([index[p[0]] for p in city.placed]))
    kit.GetPositionsAttr().Set(Vt.Vec3fArray([Gf.Vec3f(*map(float, p[1])) for p in city.placed]))
    kit.GetOrientationsAttr().Set(Vt.QuathArray([Gf.Quath(cos(p[2]/2), 0, sin(p[2]/2), 0) for p in city.placed]))
    kit.GetScalesAttr().Set(Vt.Vec3fArray([Gf.Vec3f(float(p[3])) for p in city.placed]))
    kit.GetExtentAttr().Set(kit.ComputeExtentAtTime(Usd.TimeCode.Default(), Usd.TimeCode.Default()))
    stage.GetRootLayer().Save()
    return kinds


def look_at(eye, target):
    """A camera matrix. USD cameras look along -Z."""
    return Gf.Matrix4d().SetLookAt(Gf.Vec3d(*eye), Gf.Vec3d(*target), Gf.Vec3d(0, 1, 0)).GetInverse()


def sky_picture(path, day):
    """The soft, dusty sky of the coast, or a dark one over the glow of a city. Left and right meet."""
    h, w = 512, 2048
    up = np.linspace(1, 0, h)[:, None]*np.ones((1, w))
    rng = np.random.default_rng(3)
    fx, fy = np.meshgrid(np.fft.fftfreq(w)*w, np.fft.fftfreq(h)*h*2.5)
    f = np.hypot(fx, fy)
    wave = np.fft.fft2(rng.standard_normal((h, w)))*np.where((f > 1) & (f < 160), np.maximum(f, 1)**-1.7, 0)
    cloud = np.fft.ifft2(wave).real
    cloud = np.clip((cloud-np.quantile(cloud, .45))/(cloud.max()*.55), 0, 1)*np.clip(up*4, 0, 1)
    low, high, white = [np.array(c) for c in (((.80, .80, .76), (.42, .58, .76), (.90, .90, .87)) if day else ((.19, .175, .20), (.035, .05, .11), (.12, .12, .15)))]
    t = np.clip(up, 0, 1)[..., None]**.55
    colour = low*(1-t)+high*t
    colour = colour+(white-colour)*(cloud*(.75 if day else .6))[..., None]
    if not day:
        y, x = rng.integers(0, int(h*.75), 700), rng.integers(0, w, 700)
        colour[y, x] += (rng.random(700)**4*.8*(1-cloud[y, x]))[:, None]
    Image.fromarray((np.clip(colour, 0, 1)*255).astype(np.uint8)).save(path, quality=92)


def sky_dome(stage, out, name):
    """A dome that shines by itself, for viewers that do not draw a DomeLight."""
    (out/'sky').mkdir(exist_ok=True)
    sky_picture(out/'sky'/f'sky-{name}.jpg', name == 'day')
    r, n, m = 1500, 48, 12
    points, uv, faces = [], [], []
    for j in range(m+1):
        a = -.06+(pi/2+.06)*j/m
        for i in range(n+1):
            t = 2*pi*i/n
            points.append(Gf.Vec3f(90+r*cos(a)*cos(t), r*sin(a), 90+r*cos(a)*sin(t)))
            uv.append(Gf.Vec2f(i/n, max(0, a)/(pi/2)))
    for j in range(m):
        for i in range(n):
            k = j*(n+1)+i
            faces += [k, k+n+1, k+n+2, k+1]
    mesh = UsdGeom.Mesh.Define(stage, '/LasFlores/SkyDome')
    mesh.GetPointsAttr().Set(Vt.Vec3fArray(points))
    mesh.GetFaceVertexCountsAttr().Set(Vt.IntArray(len(faces)//4, 4))
    mesh.GetFaceVertexIndicesAttr().Set(Vt.IntArray(faces))
    mesh.GetSubdivisionSchemeAttr().Set(UsdGeom.Tokens.none)
    mesh.GetDoubleSidedAttr().Set(True)
    mesh.GetExtentAttr().Set(UsdGeom.PointBased.ComputeExtent(mesh.GetPointsAttr().Get()))
    UsdGeom.PrimvarsAPI(mesh).CreatePrimvar('st', Sdf.ValueTypeNames.TexCoord2fArray, UsdGeom.Tokens.vertex).Set(Vt.Vec2fArray(uv))
    look = Sdf.Path('/LasFlores/Looks/Sky')
    m_ = UsdShade.Material.Define(stage, look)
    s, t, st = [UsdShade.Shader.Define(stage, look.AppendChild(n)) for n in ('Surface', 'Glow', 'St')]
    s.CreateIdAttr('UsdPreviewSurface')
    t.CreateIdAttr('UsdUVTexture')
    st.CreateIdAttr('UsdPrimvarReader_float2')
    st.CreateInput('varname', Sdf.ValueTypeNames.String).Set('st')
    st.CreateOutput('result', Sdf.ValueTypeNames.Float2)
    t.CreateInput('file', Sdf.ValueTypeNames.Asset).Set(f'./sky/sky-{name}.jpg')
    t.CreateInput('sourceColorSpace', Sdf.ValueTypeNames.Token).Set('sRGB')
    t.CreateInput('wrapT', Sdf.ValueTypeNames.Token).Set('clamp')
    t.CreateInput('st', Sdf.ValueTypeNames.Float2).ConnectToSource(st.ConnectableAPI(), 'result')
    t.CreateOutput('rgb', Sdf.ValueTypeNames.Float3)
    s.CreateInput('diffuseColor', Sdf.ValueTypeNames.Color3f).Set(Gf.Vec3f(0))
    s.CreateInput('roughness', Sdf.ValueTypeNames.Float).Set(1)
    s.CreateInput('emissiveColor', Sdf.ValueTypeNames.Color3f).ConnectToSource(t.ConnectableAPI(), 'rgb')
    m_.CreateSurfaceOutput().ConnectToSource(s.ConnectableAPI(), 'surface')
    UsdShade.MaterialBindingAPI.Apply(mesh.GetPrim()).Bind(m_)


def lit_windows(stage, city):
    """People are at home: a pane that shines, just in front of the glass, in a third of the windows."""
    rng = random.Random(7)
    root = UsdGeom.PointInstancer.Define(stage, '/LasFlores/Windows')
    shapes = {'wall-window': (-.68, .68, .97, 2.13), 'wall-balcony': (-.43, .43, .17, 2.23)}
    colours = {'Warm': (1.0, .62, .26), 'White': (.85, .88, .80), 'Screen': (.30, .45, .85)}
    kinds = []
    for shape, (x0, x1, y0, y1) in shapes.items():
        for colour, value in colours.items():
            mesh = UsdGeom.Mesh.Define(stage, root.GetPath().AppendChild(shape.replace('-', '_')+'_'+colour))
            mesh.GetPointsAttr().Set(Vt.Vec3fArray([Gf.Vec3f(x0, y0, -.088), Gf.Vec3f(x1, y0, -.088), Gf.Vec3f(x1, y1, -.088), Gf.Vec3f(x0, y1, -.088)]))
            mesh.GetFaceVertexCountsAttr().Set(Vt.IntArray([4]))
            mesh.GetFaceVertexIndicesAttr().Set(Vt.IntArray([0, 1, 2, 3]))
            mesh.GetSubdivisionSchemeAttr().Set(UsdGeom.Tokens.none)
            mesh.GetExtentAttr().Set(UsdGeom.PointBased.ComputeExtent(mesh.GetPointsAttr().Get()))
            look = f'/LasFlores/Looks/Window{colour}'
            m, s = UsdShade.Material.Define(stage, look), UsdShade.Shader.Define(stage, look+'/Surface')
            s.CreateIdAttr('UsdPreviewSurface')
            s.CreateInput('diffuseColor', Sdf.ValueTypeNames.Color3f).Set(Gf.Vec3f(0))
            s.CreateInput('emissiveColor', Sdf.ValueTypeNames.Color3f).Set(Gf.Vec3f(*value)*(.35 if colour == 'Screen' else .7))
            m.CreateSurfaceOutput().ConnectToSource(s.ConnectableAPI(), 'surface')
            UsdShade.MaterialBindingAPI.Apply(mesh.GetPrim()).Bind(m)
            root.GetPrototypesRel().AddTarget(mesh.GetPath())
            kinds.append((shape, colour))
    lit = [(kinds.index((name, rng.choice(('Warm', 'Warm', 'Warm', 'White', 'White', 'Screen')))), at, turn) for name, at, turn in city.windows if rng.random() < .34]
    root.GetProtoIndicesAttr().Set(Vt.IntArray([k for k, *_ in lit]))
    root.GetPositionsAttr().Set(Vt.Vec3fArray([Gf.Vec3f(*map(float, at)) for _, at, _ in lit]))
    root.GetOrientationsAttr().Set(Vt.QuathArray([Gf.Quath(cos(t/2), 0, sin(t/2), 0) for *_, t in lit]))
    root.GetExtentAttr().Set(root.ComputeExtentAtTime(Usd.TimeCode.Default(), Usd.TimeCode.Default()))


def write_light(out, name, city, blocks):
    stage = new_stage(out/f'{name}.usda')
    stage.GetRootLayer().subLayerPaths.append('./city.usda')
    stage.SetDefaultPrim(stage.GetPrimAtPath('/LasFlores'))
    stage.GetRootLayer().defaultPrim = 'LasFlores'
    for camera, (eye, target, lens) in blocks.items():
        c = UsdGeom.Camera.Define(stage, f'/LasFlores/Cameras/{camera}')
        c.AddTransformOp().Set(look_at(eye, target))
        c.CreateHorizontalApertureAttr(36.0)
        c.CreateVerticalApertureAttr(20.25)
        c.CreateFocalLengthAttr(float(lens))
        c.CreateClippingRangeAttr(Gf.Vec2f(.15, 3200))
    lights = '/LasFlores/Lights'
    day = name == 'day'
    sky_dome(stage, out, name)
    sun = UsdLux.DistantLight.Define(stage, f'{lights}/{"Sun" if day else "Moon"}')
    sun.CreateIntensityAttr(3.2 if day else .10)
    sun.CreateColorAttr(Gf.Vec3f(1, .91, .78) if day else Gf.Vec3f(.55, .66, 1))
    sun.AddTransformOp().Set(look_at((60, 75, 85) if day else (-50, 90, 40), (0, 0, 0)))
    sky = UsdLux.DomeLight.Define(stage, f'{lights}/Sky')
    sky.CreateIntensityAttr(.85 if day else .05)
    sky.CreateColorAttr(Gf.Vec3f(.78, .86, 1) if day else Gf.Vec3f(.35, .45, .8))
    if not day:
        for kind, places, power, colour, radius in (('Lamp', city.lamps, 60, (1, .70, .36), .15), ('Shop', city.shops, 9, (.93, .96, 1), .1)):
            for i, at in enumerate(places):
                l = UsdLux.SphereLight.Define(stage, f'{lights}/{kind}{i:03}')
                l.CreateIntensityAttr(power)
                l.CreateRadiusAttr(radius)
                l.CreateColorAttr(Gf.Vec3f(*colour))
                l.AddTranslateOp().Set(Gf.Vec3d(*map(float, at)))
    if not day:
        lit_windows(stage, city)
    stage.GetRootLayer().Save()


CAMERAS = {
    'Overview': ((228, 88, 258), (92, 2, 84), 30),
    'Market': ((58, 1.8, 133), (68, 3.4, 100), 24),
    'Avenue': ((99.6, 1.7, 158), (94.5, 6.2, 100), 24),
    'Calle': ((46.5, 1.75, 113.2), (70, 2.9, 109.5), 24),
    'Corner': ((138, 1.7, 152.5), (150, 5.2, 139), 22),
    'Rooftops': ((101, 21, 186), (89, 6, 92), 26),
    'Station': ((66, 3.6, 127), (91, 7.9, 108.5), 24),
    'Platform': ((88.7, 11.15, 134), (91.2, 10.9, 100), 22),
    'Hill': ((66, 19, 42), (80, 17, -60), 30),
}


def main(out):
    known = json.loads((out/'assets.json').read_text())
    city, end_x, end_z = make(known)
    kinds = write_city(city, end_x, end_z, out)
    for name in ('day', 'night'):
        write_light(out, name, city, CAMERAS)
    count = Counter(p[0][0] for p in city.placed)
    triangles = sum(known[n]['triangles'][lod] for (n, lod, _), *_ in city.placed)
    print(f'{len(city.placed)} pieces of {len(kinds)} kinds, {triangles/1e6:.1f} million triangles, {end_x} x {end_z} m, {len(city.lamps)} lamps, {len(city.shops)} open shops')
    print(dict(count.most_common(12)))


if __name__ == '__main__':
    main(Path(sys.argv[1]))
