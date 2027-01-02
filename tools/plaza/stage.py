"""Write the square on the map as a USD stage, with each texture only once.

From the repository root, after place.py:
    target/venv/bin/python tools/plaza/stage.py target/plaza_stage

    plaza.usda    everything: three PointInstancers (Terminal, Square, Town), the ground, the river, the roads, light and cameras
    assets/       one file for each piece and version
    textures/     the pictures that they share
"""
from hashlib import sha1
import io
import json
from math import cos, sin
from pathlib import Path
import struct
import sys

import numpy as np
from PIL import Image
from pxr import Gf, Kind, Sdf, Usd, UsdGeom, UsdLux, UsdShade, Vt

ROOT = Path(__file__).resolve().parents[2]
SIDE = 1024
V = Sdf.ValueTypeNames


def plain(name):
    return ''.join(c if c.isalnum() else '_' for c in name)


def glb(path):
    data = path.read_bytes()
    size = struct.unpack('<I', data[12:16])[0]
    return json.loads(data[20:20+size]), memoryview(data)[28+size:]


def array(doc, blob, i):
    a = doc['accessors'][i]
    v = doc['bufferViews'][a['bufferView']]
    kind = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[a['componentType']]
    wide = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)[a['type']]
    at, step = v.get('byteOffset', 0)+a.get('byteOffset', 0), v.get('byteStride')
    if step and step != wide*np.dtype(kind).itemsize:
        rows = np.frombuffer(blob, 'u1', step*(a['count']-1)+wide*np.dtype(kind).itemsize, at)
        out = np.stack([rows[k*step:k*step+wide*np.dtype(kind).itemsize] for k in range(a['count'])]).copy().view(kind)
    else:
        out = np.frombuffer(blob, kind, a['count']*wide, at)
    out = out.reshape(-1, wide) if wide > 1 else out
    return out/np.iinfo(out.dtype).max if a.get('normalized') else out


class Writer:
    def __init__(self, out):
        self.out, self.seen, self.before = out, {}, 0
        (out/'assets').mkdir(parents=True, exist_ok=True)
        (out/'textures').mkdir(exist_ok=True)

    def picture(self, doc, blob, texture):
        """The path of a picture. The same bytes give the same file, whatever piece they come from."""
        image = doc['images'][doc['textures'][texture]['source']]
        v = doc['bufferViews'][image['bufferView']]
        raw = bytes(blob[v.get('byteOffset', 0):v.get('byteOffset', 0)+v['byteLength']])
        self.before += len(raw)
        key = sha1(raw).hexdigest()[:16]
        if key not in self.seen:
            im = Image.open(io.BytesIO(raw)).convert('RGB')
            if max(im.size) > SIDE:
                im.thumbnail((SIDE, SIDE), Image.LANCZOS)
            im.save(self.out/'textures'/f'{key}.jpg', quality=88, subsampling=0)
            self.seen[key] = f'../textures/{key}.jpg'
        return self.seen[key]

    def material(self, stage, path, m, doc, blob):
        mat = UsdShade.Material.Define(stage, path)
        s, st = UsdShade.Shader.Define(stage, path.AppendChild('Surface')), UsdShade.Shader.Define(stage, path.AppendChild('St'))
        s.CreateIdAttr('UsdPreviewSurface')
        mat.CreateSurfaceOutput().ConnectToSource(s.ConnectableAPI(), 'surface')
        st.CreateIdAttr('UsdPrimvarReader_float2')
        st.CreateInput('varname', V.String).Set('st')
        st.CreateOutput('result', V.Float2)

        def texture(name, i, space, scale=None, bias=None):
            t = UsdShade.Shader.Define(stage, path.AppendChild(name))
            t.CreateIdAttr('UsdUVTexture')
            t.CreateInput('file', V.Asset).Set(self.picture(doc, blob, i))
            t.CreateInput('sourceColorSpace', V.Token).Set(space)
            t.CreateInput('st', V.Float2).ConnectToSource(st.ConnectableAPI(), 'result')
            for w in ('wrapS', 'wrapT'):
                t.CreateInput(w, V.Token).Set('repeat')
            if scale:
                t.CreateInput('scale', V.Float4).Set(Gf.Vec4f(*scale))
            if bias:
                t.CreateInput('bias', V.Float4).Set(Gf.Vec4f(*bias))
            for o, k in (('rgb', V.Float3), ('r', V.Float), ('g', V.Float), ('b', V.Float)):
                t.CreateOutput(o, k)
            return t

        def put(name, kind, value=None, t=None, channel=None):
            i = s.CreateInput(name, kind)
            i.ConnectToSource(t.ConnectableAPI(), channel) if t else i.Set(value)
        p = m.get('pbrMetallicRoughness', {})
        base = p.get('baseColorFactor', (1, 1, 1, 1))
        if 'baseColorTexture' in p:
            put('diffuseColor', V.Color3f, t=texture('Colour', p['baseColorTexture']['index'], 'sRGB', (*base[:3], 1) if tuple(base[:3]) != (1, 1, 1) else None), channel='rgb')
        else:
            put('diffuseColor', V.Color3f, Gf.Vec3f(*base[:3]))
        if 'metallicRoughnessTexture' in p:
            t = texture('Orm', p['metallicRoughnessTexture']['index'], 'raw')
            put('roughness', V.Float, t=t, channel='g')
            put('metallic', V.Float, t=t, channel='b')
        else:
            put('roughness', V.Float, float(p.get('roughnessFactor', 1)))
            put('metallic', V.Float, float(p.get('metallicFactor', 1)))
        if 'normalTexture' in m:
            put('normal', V.Normal3f, t=texture('Normal', m['normalTexture']['index'], 'raw', (2, 2, 2, 1), (-1, -1, -1, 0)), channel='rgb')
        glow = np.array(m.get('emissiveFactor', (0, 0, 0)), float)*m.get('extensions', {}).get('KHR_materials_emissive_strength', {}).get('emissiveStrength', 1)
        if 'emissiveTexture' in m:
            put('emissiveColor', V.Color3f, t=texture('Glow', m['emissiveTexture']['index'], 'sRGB', (*map(float, glow), 1)), channel='rgb')
        elif glow.any():
            put('emissiveColor', V.Color3f, Gf.Vec3f(*map(float, glow)))
        if m.get('alphaMode') == 'BLEND':
            put('opacity', V.Float, float(base[3]))
        return mat

    def asset(self, file):
        name = plain('_'.join(Path(file).with_suffix('').parts[1:]))
        path = self.out/'assets'/f'{name}.usdc'
        path.unlink(missing_ok=True)
        doc, blob = glb(ROOT/file)
        stage = Usd.Stage.CreateNew(str(path))
        UsdGeom.SetStageUpAxis(stage, UsdGeom.Tokens.y)
        UsdGeom.SetStageMetersPerUnit(stage, 1)
        root = Sdf.Path('/Piece')
        top = UsdGeom.Xform.Define(stage, root)
        stage.SetDefaultPrim(top.GetPrim())
        Usd.ModelAPI(top.GetPrim()).SetKind(Kind.Tokens.component)
        UsdGeom.Scope.Define(stage, root.AppendChild('Looks'))
        looks = [self.material(stage, root.AppendPath(f'Looks/M{i:02}'), m, doc, blob) for i, m in enumerate(doc.get('materials', []))]
        vec3 = lambda a: Vt.Vec3fArray.FromNumpy(np.ascontiguousarray(a, np.float32))
        k = 0
        for node in doc['nodes']:
            assert not {'matrix', 'rotation', 'translation', 'scale'} & node.keys(), file
            for prim in doc['meshes'][node['mesh']]['primitives'] if 'mesh' in node else ():
                at = prim['attributes']
                points, faces = array(doc, blob, at['POSITION']), array(doc, blob, prim['indices'])
                mesh = UsdGeom.Mesh.Define(stage, root.AppendChild(f'Part{k:02}'))
                k += 1
                mesh.GetPointsAttr().Set(vec3(points))
                mesh.GetNormalsAttr().Set(vec3(array(doc, blob, at['NORMAL'])))
                mesh.SetNormalsInterpolation(UsdGeom.Tokens.vertex)
                mesh.GetFaceVertexCountsAttr().Set(Vt.IntArray(len(faces)//3, 3))
                mesh.GetFaceVertexIndicesAttr().Set(Vt.IntArray.FromNumpy(faces.astype(np.int32)))
                mesh.GetExtentAttr().Set(vec3(np.stack([points.min(0), points.max(0)])))
                mesh.GetSubdivisionSchemeAttr().Set(UsdGeom.Tokens.none)
                pv = UsdGeom.PrimvarsAPI(mesh)
                if 'TEXCOORD_0' in at:
                    uv = np.array(array(doc, blob, at['TEXCOORD_0']), np.float32)
                    uv[:, 1] = 1-uv[:, 1]
                    pv.CreatePrimvar('st', V.TexCoord2fArray, UsdGeom.Tokens.vertex).Set(Vt.Vec2fArray.FromNumpy(uv))
                if 'COLOR_0' in at:
                    c = np.asarray(array(doc, blob, at['COLOR_0']), np.float32)[:, :3]
                    pv.CreatePrimvar('displayColor', V.Color3fArray, UsdGeom.Tokens.vertex).Set(vec3(c))
                UsdShade.MaterialBindingAPI.Apply(mesh.GetPrim()).Bind(looks[prim['material']])
        stage.GetRootLayer().Save()
        return name


def grid(stage, path, g, look, colour=None):
    rows, cols = g.shape[:2]
    i = np.arange(rows*cols).reshape(rows, cols)
    f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    p = g.reshape(-1, 3).astype(np.float32)
    n = np.cross(p[f[:, 1]]-p[f[:, 0]], p[f[:, 2]]-p[f[:, 0]])
    if n[:, 1].sum() < 0:
        f = f[:, ::-1]
    mesh = UsdGeom.Mesh.Define(stage, path)
    mesh.GetPointsAttr().Set(Vt.Vec3fArray.FromNumpy(p))
    mesh.GetFaceVertexCountsAttr().Set(Vt.IntArray(len(f), 4))
    mesh.GetFaceVertexIndicesAttr().Set(Vt.IntArray.FromNumpy(np.ascontiguousarray(f, np.int32).ravel()))
    mesh.GetSubdivisionSchemeAttr().Set(UsdGeom.Tokens.none)
    mesh.GetExtentAttr().Set(UsdGeom.PointBased.ComputeExtent(mesh.GetPointsAttr().Get()))
    if colour is not None:
        UsdGeom.PrimvarsAPI(mesh).CreatePrimvar('displayColor', V.Color3fArray, UsdGeom.Tokens.vertex).Set(Vt.Vec3fArray.FromNumpy((colour.reshape(-1, 3)*.6).astype(np.float32)))
    UsdShade.MaterialBindingAPI.Apply(mesh.GetPrim()).Bind(look)


def colour_look(stage, name, colour, rough):
    """A plain surface. Without a colour it takes `displayColor` of the mesh."""
    path = Sdf.Path(f'/ViejaLasFlores/Looks/{name}')
    m, s = UsdShade.Material.Define(stage, path), UsdShade.Shader.Define(stage, path.AppendChild('Surface'))
    s.CreateIdAttr('UsdPreviewSurface')
    s.CreateInput('roughness', V.Float).Set(rough)
    i = s.CreateInput('diffuseColor', V.Color3f)
    if colour:
        i.Set(Gf.Vec3f(*colour))
    else:
        r = UsdShade.Shader.Define(stage, path.AppendChild('Colour'))
        r.CreateIdAttr('UsdPrimvarReader_float3')
        r.CreateInput('varname', V.String).Set('displayColor')
        r.CreateOutput('result', V.Float3)
        i.ConnectToSource(r.ConnectableAPI(), 'result')
    m.CreateSurfaceOutput().ConnectToSource(s.ConnectableAPI(), 'surface')
    return m


CAMERAS = {'Air': ((170, 92, 352), (241, 14, 40), 60), 'Arrival': ((119, 9.6, 79.5), (256, 4.5, 73), 50), 'OnFoot': ((207.5, 1.75, 76.3), (256, 5.6, 72.5), 62), 'River': ((428, 2.2, 206), (316, 7.5, 92), 58), 'Square': ((235, 5.6, 81.5), (259.5, 6.6, 46), 66)}


def main(out):
    data, info = np.load(out/'place.npz'), json.loads((out/'place.json').read_text())
    w = Writer(out)
    names = [w.asset(f) for f in info['files']]
    path = out/'plaza.usda'
    path.unlink(missing_ok=True)
    stage = Usd.Stage.CreateNew(str(path))
    UsdGeom.SetStageUpAxis(stage, UsdGeom.Tokens.y)
    UsdGeom.SetStageMetersPerUnit(stage, 1)
    root = Sdf.Path('/ViejaLasFlores')
    top = UsdGeom.Xform.Define(stage, root).GetPrim()
    stage.SetDefaultPrim(top)
    m = info['map']
    stage.GetRootLayer().documentation = f"The Plaza Mayor of Vieja Las Flores on the map of Las Flores. Stage (sx, sy, sz) is map ({m['x']} + sx, {m['height']:g} + sy, {m['z']} + sz). Made by tools/plaza."
    UsdGeom.Scope.Define(stage, root.AppendChild('Looks'))
    index, at, first = data['index'], data['at'], 0
    for group, count in info['groups'].items():
        rows = slice(first, first+count)
        first += count
        kit = UsdGeom.PointInstancer.Define(stage, root.AppendChild(group.capitalize()))
        used = np.unique(index[rows])
        for u in used:
            p = UsdGeom.Xform.Define(stage, kit.GetPath().AppendPath('Pieces/'+names[u]))
            p.GetPrim().GetReferences().AddReference(f'./assets/{names[u]}.usdc')
            kit.GetPrototypesRel().AddTarget(p.GetPath())
        a = at[rows]
        kit.GetProtoIndicesAttr().Set(Vt.IntArray.FromNumpy(np.searchsorted(used, index[rows]).astype(np.int32)))
        kit.GetPositionsAttr().Set(Vt.Vec3fArray.FromNumpy(a[:, :3].copy()))
        kit.GetOrientationsAttr().Set(Vt.QuathArray([Gf.Quath(cos(t/2), 0, sin(t/2), 0) for t in a[:, 3].tolist()]))
        kit.GetScalesAttr().Set(Vt.Vec3fArray.FromNumpy(a[:, 4:7].copy()))
        kit.GetExtentAttr().Set(kit.ComputeExtentAtTime(Usd.TimeCode.Default(), Usd.TimeCode.Default()))
    land, road, water = colour_look(stage, 'Land', None, .95), colour_look(stage, 'Road', (.10, .097, .093), .9), colour_look(stage, 'Water', (.05, .08, .065), .08)
    grid(stage, root.AppendChild('Land'), data['ground'], land, data['colour'])
    grid(stage, root.AppendChild('River'), data['water'], water)
    for k in data.files:
        if k.startswith('road_') and len(data[k]) > 1:
            grid(stage, root.AppendChild(plain(k).title().replace('_', '')), data[k], road)
    sun = UsdLux.DistantLight.Define(stage, root.AppendPath('Lights/Sun'))
    sun.CreateIntensityAttr(3.2)
    sun.CreateAngleAttr(.53)
    sun.CreateColorAttr(Gf.Vec3f(1, .91, .78))
    look = lambda eye, to: Gf.Matrix4d().SetLookAt(Gf.Vec3d(*eye), Gf.Vec3d(*to), Gf.Vec3d(0, 1, 0)).GetInverse()
    sun.AddTransformOp().Set(look((70, 75, 85), (0, 0, 0)))
    sky = UsdLux.DomeLight.Define(stage, root.AppendPath('Lights/Sky'))
    sky.CreateIntensityAttr(.85)
    sky.CreateColorAttr(Gf.Vec3f(.78, .86, 1))
    for name, (eye, to, fov) in CAMERAS.items():
        c = UsdGeom.Camera.Define(stage, root.AppendPath(f'Cameras/{name}'))
        c.AddTransformOp().Set(look(eye, to))
        c.CreateHorizontalApertureAttr(36.)
        c.CreateVerticalApertureAttr(20.25)
        c.CreateFocalLengthAttr(float(18/np.tan(np.radians(fov)/2)))
        c.CreateClippingRangeAttr(Gf.Vec2f(.15, 60000))
    stage.GetRootLayer().Save()
    size = lambda d: sum(f.stat().st_size for f in (out/d).iterdir())/1e6
    print(f"{len(names)} assets {size('assets'):.0f} MB, {len(w.seen)} textures {size('textures'):.0f} MB instead of {w.before/1e6:.0f} MB, stage {path.stat().st_size/1e6:.1f} MB")


if __name__ == '__main__':
    main(Path(sys.argv[1]))
