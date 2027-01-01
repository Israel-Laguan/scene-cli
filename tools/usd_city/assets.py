"""Turn the pieces of the street kit into USD assets, one folder each, with their LODs and wall colours as variants.

From the repository root, after tools/city_kit/detail.py:
    python tools/usd_city/assets.py target/city_kit_final target/usd_city_stage

An asset is one Mesh, so a PointInstancer can use it as it is. Its variant sets:
    lod    full, and lod1 and lod2 where the kit has them
    paint  turquoise and the other wall colours. Only the full piece has them; a simpler one keeps turquoise
"""
import json
from pathlib import Path
import struct
import sys

import numpy as np
from PIL import Image
from pxr import Gf, Kind, Sdf, Usd, UsdGeom, UsdShade, Vt

SIDE = 1024  # A city does not need the 2048 px of the kit.
SHARP = {'metro-platform', 'metro-platform-roof', 'metro-access'}  # These are big, so they keep them.


def identifier(name):
    return name.replace('-', '_')


def read(path):
    """Points, normals, texture coordinates and triangles of a GLB with one mesh."""
    data = path.read_bytes()
    size = struct.unpack('<I', data[12:16])[0]
    doc, blob = json.loads(data[20:20+size]), data[28+size:]

    def array(i):
        a = doc['accessors'][i]
        v = doc['bufferViews'][a['bufferView']]
        kind = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[a['componentType']]
        wide = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)[a['type']]
        out = np.frombuffer(blob, kind, a['count']*wide, v.get('byteOffset', 0)+a.get('byteOffset', 0))
        return out.reshape(-1, wide) if wide > 1 else out
    primitive, = doc['meshes'][0]['primitives']
    at = primitive['attributes']
    uv = array(at['TEXCOORD_0']).copy()
    uv[:, 1] = 1-uv[:, 1]
    return array(at['POSITION']), array(at['NORMAL']), uv, array(primitive['indices']).reshape(-1, 3)


def shape(mesh, file):
    points, normals, uv, faces = read(file)
    vec3 = lambda a: Vt.Vec3fArray.FromNumpy(np.ascontiguousarray(a, np.float32))
    mesh.GetPointsAttr().Set(vec3(points))
    mesh.GetNormalsAttr().Set(vec3(normals))
    mesh.SetNormalsInterpolation(UsdGeom.Tokens.vertex)
    mesh.GetFaceVertexCountsAttr().Set(Vt.IntArray(len(faces), 3))
    mesh.GetFaceVertexIndicesAttr().Set(Vt.IntArray.FromNumpy(faces.astype(np.int32).ravel()))
    mesh.GetExtentAttr().Set(vec3(np.stack([points.min(0), points.max(0)])))
    st = UsdGeom.PrimvarsAPI(mesh).CreatePrimvar('st', Sdf.ValueTypeNames.TexCoord2fArray, UsdGeom.Tokens.vertex)
    st.Set(Vt.Vec2fArray.FromNumpy(np.ascontiguousarray(uv, np.float32)))


def picture(source, target, side):
    if not target.exists():
        target.parent.mkdir(parents=True, exist_ok=True)
        Image.open(source).convert('RGB').resize((side, side), Image.LANCZOS).save(target, quality=88, subsampling=0)
    return './'+str(Path('textures')/target.name)


def material(stage, path, colour, normal, orm, glow):
    m = UsdShade.Material.Define(stage, path)
    surface = UsdShade.Shader.Define(stage, path.AppendChild('Surface'))
    surface.CreateIdAttr('UsdPreviewSurface')
    m.CreateSurfaceOutput().ConnectToSource(surface.ConnectableAPI(), 'surface')
    st = UsdShade.Shader.Define(stage, path.AppendChild('St'))
    st.CreateIdAttr('UsdPrimvarReader_float2')
    st.CreateInput('varname', Sdf.ValueTypeNames.String).Set('st')
    st.CreateOutput('result', Sdf.ValueTypeNames.Float2)

    def texture(name, file, space):
        t = UsdShade.Shader.Define(stage, path.AppendChild(name))
        t.CreateIdAttr('UsdUVTexture')
        t.CreateInput('file', Sdf.ValueTypeNames.Asset).Set(file)
        t.CreateInput('sourceColorSpace', Sdf.ValueTypeNames.Token).Set(space)
        t.CreateInput('st', Sdf.ValueTypeNames.Float2).ConnectToSource(st.ConnectableAPI(), 'result')
        for wrap in ('wrapS', 'wrapT'):
            t.CreateInput(wrap, Sdf.ValueTypeNames.Token).Set('clamp')
        for out, kind in (('rgb', 'Float3'), ('r', 'Float'), ('g', 'Float'), ('b', 'Float')):
            t.CreateOutput(out, getattr(Sdf.ValueTypeNames, kind))
        return t
    wire = lambda name, kind, t, out: surface.CreateInput(name, getattr(Sdf.ValueTypeNames, kind)).ConnectToSource(t.ConnectableAPI(), out)
    wire('diffuseColor', 'Color3f', texture('Colour', colour, 'sRGB'), 'rgb')
    relief = texture('Normal', normal, 'raw')
    relief.CreateInput('scale', Sdf.ValueTypeNames.Float4).Set(Gf.Vec4f(2, 2, 2, 1))
    relief.CreateInput('bias', Sdf.ValueTypeNames.Float4).Set(Gf.Vec4f(-1, -1, -1, 0))
    wire('normal', 'Normal3f', relief, 'rgb')
    packed = texture('Orm', orm, 'raw')
    wire('occlusion', 'Float', packed, 'r')
    wire('roughness', 'Float', packed, 'g')
    wire('metallic', 'Float', packed, 'b')
    if glow:
        wire('emissiveColor', 'Color3f', texture('Glow', glow, 'sRGB'), 'rgb')
    return m


def asset(kit, out, rows, name):
    folder = out/'assets'/name
    folder.mkdir(parents=True, exist_ok=True)
    file = folder/f'{name}.usdc'
    file.unlink(missing_ok=True)
    stage = Usd.Stage.CreateNew(str(file))
    UsdGeom.SetStageUpAxis(stage, UsdGeom.Tokens.y)
    UsdGeom.SetStageMetersPerUnit(stage, 1)
    root = Sdf.Path('/'+identifier(name))
    mesh = UsdGeom.Mesh.Define(stage, root)
    prim = mesh.GetPrim()
    stage.SetDefaultPrim(prim)
    Usd.ModelAPI(prim).SetKind(Kind.Tokens.component)
    mesh.GetSubdivisionSchemeAttr().Set(UsdGeom.Tokens.none)
    UsdShade.MaterialBindingAPI.Apply(prim)
    UsdGeom.Scope.Define(stage, root.AppendChild('Looks'))
    label = Path(rows[0]['file']).stem
    full = 2*SIDE if name in SHARP else SIDE

    def look(where, stem, title, side, like=None):
        # A file name is used once in the whole city, so a reader that loses the folder of an asset still finds it.
        maps = lambda what, source=stem, folder_=where: folder_/'maps'/f'{source}-{what}.png'
        put = lambda what, source, tag: picture(source, folder/'textures'/f'{name}-{tag}-{what}.jpg', side)
        shared = like or title
        base = kit/'maps' if like else where/'maps'
        glow = base/f'{stem}-glow.png'
        return material(stage, root.AppendChild('Looks').AppendChild(identifier(title).capitalize()), put('colour', maps('colour'), title),
                        put('normal', base/f'{stem}-normal.png', shared), put('orm', base/f'{stem}-orm.png', shared),
                        put('glow', glow, shared) if glow.exists() else None)
    plain = look(kit, label, 'turquoise', full)
    # The first variant set is the strongest: a simpler shape brings its own material, whatever paint is chosen.
    lods, paints = prim.GetVariantSets().AddVariantSet('lod'), prim.GetVariantSets().AddVariantSet('paint')
    for row in rows:
        level = row['level']
        choice = f'lod{level}' if level else 'full'
        lods.AddVariant(choice)
        lods.SetVariantSelection(choice)
        m = look(kit, Path(row['file']).stem, choice, full >> level) if level else None
        with lods.GetVariantEditContext():
            shape(mesh, kit/row['file'])
            if m:
                UsdShade.MaterialBindingAPI(prim).Bind(m)
    lods.SetVariantSelection('full')
    for paint in ('turquoise', 'rose', 'ochre', 'lime', 'sky'):
        where = kit if paint == 'turquoise' else kit/paint
        if paint != 'turquoise' and not (where/'maps'/f'{label}-colour.png').exists():
            continue
        m = plain if paint == 'turquoise' else look(where, label, paint, full, 'turquoise')
        paints.AddVariant(paint)
        paints.SetVariantSelection(paint)
        with paints.GetVariantEditContext():
            UsdShade.MaterialBindingAPI(prim).Bind(m)
    paints.SetVariantSelection('turquoise')
    stage.GetRootLayer().Save()
    return dict(lods=[len(rows)], paints=paints.GetVariantNames(), triangles=[r['triangles'] for r in rows])


def main(kit, out):
    table = {}
    for folder in (kit, kit/'extras'):
        for file in sorted(folder.glob('*.json')):
            name = file.stem.split('-', 1)[1]
            table[name] = asset(folder, out, json.loads(file.read_text()), name)
    (out/'assets.json').write_text(json.dumps(table, indent=1)+'\n')
    size = sum(f.stat().st_size for f in (out/'assets').rglob('*') if f.is_file())
    print(len(table), 'assets,', round(size/1e6, 1), 'MB')


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:3]))
