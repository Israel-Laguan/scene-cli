"""The street kit with colour, wear and detail. So far: shop-shutter, wall-balcony, corner-ground, corner-upper, sidewalk.

Needs bpy, scipy and pillow. From the repository root:
    python tools/city_kit/detail.py target/city_kit_detail [NAME...]

Axes and origins are those of blockout.py.
"""
import json
from math import cos, pi, radians, sin
from pathlib import Path
import struct
import sys
import time

import bpy  # first, because it brings bmesh
import bmesh
import numpy as np
from PIL import Image
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blockout import CURB, FLOOR, M, THICK, Piece  # noqa: E402
import surface  # noqa: E402

KINDS = list(surface.KINDS)
SHARP = {'wall', 'trim', 'paving', 'curb'}
TEXTURE = 2048
ARC = 6.0  # The 4.71 m of a round corner carry two repeats of the pattern.


class Shape(Piece):
    def __init__(self, **notes):
        super().__init__()
        self.notes, self.hidden = notes, set()

    def grid(self, xs, ys, zs, full, kind, place=lambda x, y, z: (x, y, z)):
        """One closed skin around the cells of a grid for which full(x, y, z) is true. `place` can bend it."""
        cells = [[(a+b)/2 for a, b in zip(c, c[1:])] for c in (xs, ys, zs)]
        on = np.zeros([len(c)+2 for c in cells], bool)
        for i, x in enumerate(cells[0]):
            for j, y in enumerate(cells[1]):
                for k, z in enumerate(cells[2]):
                    on[i+1, j+1, k+1] = full(x, y, z)
        first, known = len(self.points), {}

        def point(i, j, k):
            if (i, j, k) not in known:
                known[i, j, k] = first+len(known)
                self.points.append(place(xs[i], ys[j], zs[k]))
            return known[i, j, k]
        for i, j, k in np.argwhere(on):
            for axis in range(3):
                for side in (0, 1):
                    near = [i, j, k]
                    near[axis] += 2*side-1
                    if on[tuple(near)]:
                        continue
                    corner = [i-1, j-1, k-1]
                    corner[axis] += side
                    u, v = [(1, 2), (2, 0), (0, 1)][axis]
                    ring = []
                    for du, dv in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        c = list(corner)
                        c[u] += du
                        c[v] += dv
                        ring.append(point(*c))
                    # The back, the ends and the top and bottom of a module are seldom seen, so they get fewer texels.
                    outer = corner[axis] in (0, len((xs, ys, zs)[axis])-1)
                    if (axis == 1 and side == 1) or (axis != 1 and outer):
                        self.hidden.add(len(self.faces))
                    self.faces.append(ring if side else ring[::-1])
                    self.kinds.append(kind)


def spaced(a, b, step, *also):
    n = max(1, round((b-a)/step))
    return sorted({round(a+(b-a)*i/n, 5) for i in range(n+1)}.union(round(x, 5) for x in also))


def wall(p, hole):
    a, b, c, d = hole
    p.grid([-M/2, a, b, M/2], [0, THICK], sorted({0, c, d, FLOOR}), lambda x, y, z: not (a < x < b and c < z < d), 'wall')


def bent(x, y, z):
    """x is the angle in degrees, y the depth into the wall."""
    t = radians(x-90)
    return -M/2+(M-y)*cos(t), M/2+(M-y)*sin(t), z


def bar(p, x, y, z, kind, place=None):
    p.grid(list(x), list(y), list(z), lambda *_: True, kind, place or (lambda *q: q))


def padlock(p, x, z):
    p.box((x-.05, x+.05), (.0, .03), (z+.045, z+.075), 'iron')
    p.box((x-.028, x+.028), (-.012, .014), (z-.055, z), 'iron')
    ring = [(x+.019*cos(t), .001, z+.032*sin(t)) for t in np.linspace(0, pi, 7)]
    for a, b in zip(ring, ring[1:]):
        p.rod(a, b, .0045, 'iron', 6)


def shop_shutter():
    hole = (-1.2, 1.2, 0, 2.4)
    p = Shape(ground=True, ledges=[(-1.5, 1.5, 3.0, .22)], corners=[(-1.2, 2.4), (1.2, 2.4)])
    wall(p, hole)
    for s in (-1, 1):
        x = sorted((s*1.135, s*1.2))
        p.box(x, (.03, .04), (0, 2.4), 'shutter')
        p.box(x, (.095, .105), (0, 2.4), 'shutter')
        p.box(sorted((s*1.19, s*1.2)), (.04, .095), (0, 2.4), 'shutter')
    # Curved slats that hook into each other.
    profile = [(.072, 0), (.058, .006), (.046, .022), (.042, .04), (.046, .058), (.058, .074), (.072, .08)]
    points, n = [], 28
    for i in range(n):
        points += [(y, .1+i*.082+z) for y, z in profile]
    cols = np.linspace(-1.185, 1.185, 5)
    first = len(p.points)
    front = [(x, y, z) for x in cols for y, z in points]
    p.points += front+[(x, .082, z) for x, y, z in front]
    m, half = len(points), len(front)
    at = lambda c, r, back=0: first+c*m+r+back*half
    for c in range(len(cols)-1):
        for r in range(m-1):
            p.faces.append((at(c, r), at(c+1, r), at(c+1, r+1), at(c, r+1)))
            p.faces.append((at(c, r, 1), at(c, r+1, 1), at(c+1, r+1, 1), at(c+1, r, 1)))
            p.hidden.add(len(p.faces)-1)
            p.kinds += ['shutter']*2
        for r, flip in ((0, False), (m-1, True)):
            f = (at(c, r), at(c, r, 1), at(c+1, r, 1), at(c+1, r))
            p.faces.append(f[::-1] if flip else f)
            p.kinds.append('shutter')
    for c, flip in ((0, True), (len(cols)-1, False)):
        for r in range(m-1):
            f = (at(c, r), at(c, r, 1), at(c, r+1, 1), at(c, r+1))
            p.faces.append(f if flip else f[::-1])
            p.hidden.add(len(p.faces)-1)
            p.kinds.append('shutter')
    p.box((-1.185, 1.185), (.035, .09), (.01, .1), 'shutter')
    p.box((-1.185, 1.185), (.02, .035), (.01, .03), 'iron')
    for s in (-1, 1):
        padlock(p, s*1.06, .07)
    p.rod((-.09, .0, .065), (.09, .0, .065), .007, 'iron', 8)
    for x in (-.09, .09):
        p.rod((x, .0, .065), (x, .036, .065), .007, 'iron', 8)
    bar(p, (-1.2, 1.2), (.0, .2), (-.0, .012), 'trim')
    return p


def panes(p, x0, x1, z0, z1, uprights):
    p.box((x0, x1), (.095, .105), (z0, z1), 'glass')
    w = .022
    for x in (x0+w, *uprights, x1-w):
        p.box((x-w, x+w), (.075, .125), (z0, z1), 'frame')
    for z in (z0+w, z1-w):
        p.box((x0, x1), (.078, .122), (z-w, z+w), 'frame')


def wall_balcony():
    hole = (-.45, .45, .15, 2.25)
    r, out, w = .6, .9, 1.35
    p = Shape(ledges=[(-.52, .52, 2.25, .1), (-1.35, 1.35, .95, .7), (-1.5, 1.5, 3.0, .15)], corners=[(-.45, 2.25), (.45, 2.25)])
    wall(p, hole)
    panes(p, *hole, (0,))
    p.box((-.45, .45), (.078, .122), (1.0, 1.04), 'frame')

    def outline(inset):
        e, s, t = r-inset, w-inset, out-inset
        right = [(s-e+e*sin(radians(a)), -t+e-e*cos(radians(a))) for a in range(0, 91, 9)]
        mid = [(-(s-e)+2*(s-e)*i/4, -t) for i in range(1, 4)]
        return [(-s, 0), *[(-x, y) for x, y in reversed(right)], *mid, *right, (s, 0)]

    def ring(outer, inner, z, kind):
        """A strip that follows the front, open at the wall."""
        n = len(outer)
        points = [(*q, h) for h in z for line in (outer, inner) for q in line]
        a, b, c, d = 0, n, 2*n, 3*n
        faces = [(a, b, d, c), (n-1, c+n-1, d+n-1, b+n-1)]
        for i in range(n-1):
            faces += [(a+i, a+i+1, c+i+1, c+i), (b+i, d+i, d+i+1, b+i+1), (c+i, c+i+1, d+i+1, d+i), (a+i, b+i, b+i+1, a+i+1)]
        p.solid(points, faces, kind)
    p.prism([(x, y) for x, y in outline(-.03)], (0, .15), 'trim')
    ring(outline(0), outline(.1), (.15, .9), 'wall')
    ring(outline(-.02), outline(.12), (.9, .95), 'trim')
    rail = outline(.05)
    for h, size in ((1.15, .02), (1.06, .009)):
        for a, b in zip(rail, rail[1:]):
            p.rod((*a, h), (*b, h), size, 'iron', 8)
    for i in range(0, len(rail), 4):
        p.rod((*rail[i], .94), (*rail[i], 1.15), .011, 'iron', 6)
    # The drain that leaves the stain on the front of every balcony.
    p.rod((.8, -.84, .17), (.8, -.99, .155), .022, 'iron', 10)
    return p


def corner(openings, **notes):
    deg = lambda d: d/90*ARC
    p = Shape(round=True, corners=[(deg(x), z) for a, b, c, d in openings for x in (a, b) for z in (c, d) if z > 0], **notes)
    a, b, c, d = openings[0]
    p.grid(spaced(0, 90, 3.75, a, b), [0, THICK], sorted({0, c, d, FLOOR}), lambda x, y, z: not (a < x < b and c < z < d), 'wall', bent)
    return p


def corner_ground():
    hole = (33.75, 56.25, 0, 2.3)
    p = corner([hole], ground=True, ledges=[(0, ARC, 3.0, .4)])
    a, b, c, d = hole
    # A folding door of sheet steel in four leaves, with a small grille in two of them.
    for i in range(4):
        x0, x1 = a+(b-a)*i/4+.12, a+(b-a)*(i+1)/4-.12
        bar(p, (x0, x1), (.1, .12), (.03, d), 'shutter', bent)
        for x in ((x0, x0+.8), (x1-.8, x1)):
            bar(p, x, (.085, .1), (.03, d), 'shutter', bent)
        for z in ((.03, .1), (1.02, 1.09), (d-.07, d)):
            bar(p, (x0+.8, x1-.8), (.085, .1), z, 'shutter', bent)
        if i in (1, 2):
            for k in range(6):
                x = x0+1.3+(x1-x0-2.6)*k/5
                p.rod(bent(x, .09, 1.45), bent(x, .09, 1.95), .006, 'iron', 6)
            for z in (1.45, 1.95):
                p.rod(bent(x0+1, .09, z), bent(x1-1, .09, z), .008, 'iron', 6)
    x = (a+b)/2
    p.rod(bent(x-1.2, .07, 1.15), bent(x+1.2, .07, 1.15), .011, 'iron', 8)
    bar(p, spaced(a-1, b+1, 3.75), (-.05, .2), (0, .03), 'trim', bent)
    return p


def corner_upper():
    a, b, c, d = hole = (22.5, 67.5, .95, 2.25)
    deg = lambda x: x/90*ARC
    eyebrow = (deg(15), deg(75))
    p = corner([hole], ledges=[(*eyebrow, .87, .75), (0, ARC, 3.0, .3)])
    n = 6
    edges = [a+(b-a)*i/n for i in range(n+1)]
    for x0, x1 in zip(edges, edges[1:]):
        bar(p, (x0, x1), (.095, .105), (c, d), 'glass', bent)
        for z in ((c, c+.045), (d-.045, d), (c+.9, c+.94)):
            bar(p, (x0, x1), (.078, .122), z, 'frame', bent)
    for x in edges:
        bar(p, (max(a, x-.45), min(b, x+.45)), (.072, .125), (c, d), 'frame', bent)
    arc = spaced(0, 90, 3.75)
    bar(p, arc, (-.08, 0), (0, .12), 'trim', bent)
    for z in ((.87, .95), (2.25, 2.33)):
        bar(p, spaced(15, 75, 3.75), (-.07, 0), z, 'trim', bent)
    return p


def sidewalk():
    p = Shape()
    bar(p, (-M/2, M/2), (-M/2+.15, M/2), (0, CURB), 'paving')
    bar(p, (-M/2, M/2), (-M/2, -M/2+.15), (-.1, CURB), 'curb')
    return p


PIECES = {'sidewalk': (4, sidewalk), 'shop-shutter': (8, shop_shutter), 'corner-ground': (11, corner_ground),
          'wall-balcony': (13, wall_balcony), 'corner-upper': (15, corner_upper)}


def solid_mesh(name, p):
    """Points and faces to a mesh, with the free edges rounded. Edges where two modules meet stay sharp."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(p.points, [], p.faces)
    for kind in KINDS:
        mesh.materials.append(bpy.data.materials.new(kind))
    for face, kind in zip(mesh.polygons, p.kinds):
        face.material_index = KINDS.index(kind)
    b = bmesh.new()
    b.from_mesh(mesh)
    hidden = b.faces.layers.int.new('hidden')
    b.faces.ensure_lookup_table()
    for i in p.hidden:
        b.faces[i][hidden] = 1
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    low, high = np.min(p.points, 0), np.max(p.points, 0)
    top = FLOOR if high[2] > 2 else 99

    def joint(e):
        """Both ends lie on the same side of the module."""
        p, q = (v.co for v in e.verts)
        planes = [(0, -M/2), (0, M/2), (1, M/2)]+([(2, 0), (2, top)] if top < 99 else [])
        return any(abs(p[i]-at) < 1e-4 and abs(q[i]-at) < 1e-4 for i, at in planes)
    soft = {KINDS.index(k) for k in SHARP}
    edges = [e for e in b.edges if e.is_manifold and all(f.material_index in soft for f in e.link_faces)
             and e.calc_face_angle(0) > radians(40) and not joint(e)]
    bmesh.ops.bevel(b, geom=edges, offset=.008, segments=2, profile=.5, affect='EDGES', clamp_overlap=True, material=-1)
    bmesh.ops.triangulate(b, faces=[f for f in b.faces if len(f.verts) > 4])
    b.to_mesh(mesh)
    b.free()
    return mesh


def unwrap(ob):
    mesh = ob.data
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.select_all(action='DESELECT')
    ob.select_set(True)
    bpy.ops.object.shade_smooth_by_angle(angle=radians(40))
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.smart_project(angle_limit=radians(50), island_margin=0, scale_to_bounds=False, correct_aspect=True)
    bpy.ops.object.mode_set(mode='OBJECT')
    uv, hidden = mesh.uv_layers.active.data, mesh.attributes['hidden'].data
    for f in mesh.polygons:
        if hidden[f.index].value:
            for i in f.loop_indices:
                uv[i].uv *= .25
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.select_all(action='SELECT')
    bpy.ops.uv.pack_islands(rotate=True, rotate_method='CARDINAL', scale=True, margin_method='FRACTION', margin=.0025, shape_method='AABB')
    bpy.ops.object.mode_set(mode='OBJECT')


def bake(ob, size=1024):
    """Ambient occlusion, and how near a texel is to an edge."""
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = 'CPU', 16, False
    scene.render.bake.margin = 4
    if not scene.world:
        scene.world = bpy.data.worlds.new('world')
    scene.world.light_settings.distance = .6
    out = []
    for what in ('AO', 'EMIT'):
        image = bpy.data.images.new(what, size, size, float_buffer=True, is_data=True)
        for m in ob.data.materials:
            m.use_nodes = True
            nodes, links = m.node_tree.nodes, m.node_tree.links
            nodes.clear()
            target = nodes.new('ShaderNodeTexImage')
            target.image = image
            nodes.active = target
            end = nodes.new('ShaderNodeOutputMaterial')
            if what == 'AO':
                links.new(nodes.new('ShaderNodeBsdfDiffuse').outputs[0], end.inputs[0])
                continue
            bevel, here, dot, turn, glow = (nodes.new(f'ShaderNode{n}') for n in ('Bevel', 'NewGeometry', 'VectorMath', 'Math', 'Emission'))
            bevel.samples, bevel.inputs['Radius'].default_value = 8, .03
            dot.operation, turn.operation = 'DOT_PRODUCT', 'SUBTRACT'
            turn.inputs[0].default_value = 1
            links.new(bevel.outputs[0], dot.inputs[0])
            links.new(here.outputs['True Normal'], dot.inputs[1])
            links.new(dot.outputs['Value'], turn.inputs[1])
            links.new(turn.outputs[0], glow.inputs[0])
            links.new(glow.outputs[0], end.inputs[0])
        bpy.ops.object.bake(type=what)
        pixels = np.empty(size*size*4, np.float32)
        image.pixels.foreach_get(pixels)
        small = pixels.reshape(size, size, 4)[..., 0]
        out.append(np.clip(ndimage.zoom(ndimage.gaussian_filter(small, .7), TEXTURE/size, order=1), 0, 1))
    return out


def raster(mesh):
    """For every texel: the place, the way it looks, and the material. Row 0 is the bottom, as in Blender."""
    mesh.calc_loop_triangles()
    uv = np.empty(len(mesh.loops)*2)
    mesh.uv_layers.active.data.foreach_get('uv', uv)
    uv = uv.reshape(-1, 2)*TEXTURE-.5
    place, look, kind = np.zeros((TEXTURE, TEXTURE, 3)), np.zeros((TEXTURE, TEXTURE, 3)), np.full((TEXTURE, TEXTURE), -1)
    texels = metres = 0
    for t in mesh.loop_triangles:
        q = uv[list(t.loops)]
        co = np.array([mesh.vertices[v].co for v in t.vertices])
        x0, y0 = np.maximum(np.floor(q.min(0)).astype(int), 0)
        x1, y1 = np.minimum(np.ceil(q.max(0)).astype(int), TEXTURE-1)
        (ax, ay), (bx, by), (cx, cy) = q
        area = (bx-ax)*(cy-ay)-(cx-ax)*(by-ay)
        if abs(area) < 1e-9 or x1 < x0 or y1 < y0:
            continue
        if kind_is_wall(mesh, t):
            texels, metres = texels+abs(area)/2, metres+t.area
        y, x = np.mgrid[y0:y1+1, x0:x1+1]
        v = ((x-ax)*(cy-ay)-(cx-ax)*(y-ay))/area
        w = ((bx-ax)*(y-ay)-(x-ax)*(by-ay))/area
        inside = (v >= -1e-3) & (w >= -1e-3) & (v+w <= 1+1e-3)
        ys, xs = y[inside], x[inside]
        v, w = v[inside][:, None], w[inside][:, None]
        place[ys, xs] = co[0]*(1-v-w)+co[1]*v+co[2]*w
        look[ys, xs] = t.normal
        kind[ys, xs] = t.material_index
    return place, look, kind, (texels/metres)**.5


def kind_is_wall(mesh, t):
    return not mesh.attributes['hidden'].data[t.polygon_index].value


def paint(mesh, notes, ao, edge, patterns):
    place, look, kind, density = raster(mesh)
    colour, height = np.zeros((TEXTURE, TEXTURE, 3)), np.zeros((TEXTURE, TEXTURE))
    rough, metal = np.ones((TEXTURE, TEXTURE)), np.zeros((TEXTURE, TEXTURE))
    for number, name in enumerate(KINDS):
        on = kind == number
        if not on.any():
            continue
        (x, y, z), n = place[on].T, look[on]
        if notes.get('round'):
            dx, dy = x+M/2, y-M/2
            angle, radius = np.arctan2(dy, dx), np.hypot(dx, dy)
            out = np.stack([np.cos(angle), np.sin(angle)], 1)
            s, d = (np.degrees(angle)+90)/90*ARC, M-radius
            n = np.stack([n[:, 1]*out[:, 0]-n[:, 0]*out[:, 1], -(n[:, :2]*out).sum(1), n[:, 2]], 1)
            # The pattern of a flat wall starts at x = -1.5.
            s = s-M/2
            shifted = dict(notes, ledges=[(a-M/2, b-M/2, h, l) for a, b, h, l in notes.get('ledges', ())], corners=[(a-M/2, h) for a, h in notes.get('corners', ())])
        else:
            s, d, shifted = x, y, notes
        spots = surface.Spots(patterns, s, d, z, n, ao[on], edge[on], shifted)
        colour[on] = surface.KINDS[name](spots)
        height[on], rough[on], metal[on] = spots.height, spots.rough, spots.metal
    # Spread every island over the empty texels around it, so nothing shines through at a distance.
    near = ndimage.distance_transform_edt(kind < 0, return_distances=False, return_indices=True)
    colour, height, rough, metal, ao = (a[tuple(near)] for a in (colour, height, rough, metal, ao))
    dv, du = np.gradient(height*density*1.3)
    normal = np.stack([-du, -dv, np.ones_like(du)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    orm = np.stack([.35+.65*ao, rough, metal], -1)
    return colour, normal*.5+.5, orm, density


def finish(ob, maps, name, folder):
    mesh = ob.data
    images = []
    for label, pixels in zip(('colour', 'normal', 'orm'), maps):
        file = folder/f'{name}-{label}.png'
        Image.fromarray((np.clip(pixels[::-1], 0, 1)*255+.5).astype(np.uint8)).save(file)
        image = bpy.data.images.load(str(file))
        image.colorspace_settings.name = 'sRGB' if label == 'colour' else 'Non-Color'
        images.append(image)
    mesh.materials.clear()
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    shader = nodes['Principled BSDF']
    textures = [nodes.new('ShaderNodeTexImage') for _ in images]
    for node, image in zip(textures, images):
        node.image = image
    links.new(textures[0].outputs[0], shader.inputs['Base Color'])
    relief = nodes.new('ShaderNodeNormalMap')
    links.new(textures[1].outputs[0], relief.inputs['Color'])
    links.new(relief.outputs[0], shader.inputs['Normal'])
    split = nodes.new('ShaderNodeSeparateColor')
    links.new(textures[2].outputs[0], split.inputs[0])
    links.new(split.outputs['Green'], shader.inputs['Roughness'])
    links.new(split.outputs['Blue'], shader.inputs['Metallic'])
    mesh.materials.append(m)
    mesh.polygons.foreach_set('material_index', [0]*len(mesh.polygons))
    mesh.attributes.remove(mesh.attributes['hidden'])


def add_occlusion(path):
    """Blender leaves out the occlusion that is in the red channel. Say so in the file."""
    data = path.read_bytes()
    size = struct.unpack('<I', data[12:16])[0]
    doc = json.loads(data[20:20+size])
    for m in doc['materials']:
        m['occlusionTexture'] = dict(index=m['pbrMetallicRoughness']['metallicRoughnessTexture']['index'])
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    rest = data[20+size:]
    path.write_bytes(b'glTF'+struct.pack('<II', 2, 20+len(text)+len(rest))+struct.pack('<I', len(text))+b'JSON'+text+rest)


def main(out, names):
    out.mkdir(parents=True, exist_ok=True)
    maps = out/'maps'
    maps.mkdir(exist_ok=True)
    patterns = surface.Patterns()
    for name in names or PIECES:
        began = time.monotonic()
        number, make = PIECES[name]
        bpy.ops.wm.read_factory_settings(use_empty=True)
        p = make()
        mesh = solid_mesh(name, p)
        ob = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(ob)
        unwrap(ob)
        ao, edge = bake(ob)
        *layers, density = paint(mesh, p.notes, ao, edge, patterns)
        finish(ob, layers, name, maps)
        file = out/f'{number:02}-{name}.glb'
        bpy.ops.export_scene.gltf(filepath=str(file), use_selection=True, export_yup=True, export_tangents=True, export_image_format='JPEG', export_image_quality=88)
        add_occlusion(file)
        mesh.calc_loop_triangles()
        print(f'{name}: {len(mesh.loop_triangles)} triangles, {density:.0f} texels per metre, {file.stat().st_size/1e6:.1f} MB, {time.monotonic()-began:.0f} s', flush=True)


if __name__ == '__main__':
    main(Path(sys.argv[1]), sys.argv[2:])
