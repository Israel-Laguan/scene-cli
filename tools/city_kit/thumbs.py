"""Draw a square picture of each finished piece for its listing, and one of all LODs side by side.

From the `tools` folder: python3 -m city_kit.thumbs ../target/city_kit_final ../target/city_kit_thumbs
"""
import json
from math import radians, tan
from pathlib import Path
import sys

from verification import mcp

ROOT = Path(__file__).resolve().parents[2]
FOV = 32


def light(name, pos, strength, colour, shadow=False):
    return {name: dict(id=name, kind='directional', pos=pos, target=[0, 0, 0], colorHex=colour, intensity=strength, castShadow=shadow)}


def main(kit, out):
    kit, out = kit.resolve(), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out/'library.json').write_text('[]')
    empty = dict(schemaVersion=2, id='thumb', name='Thumbnail', fps=24, renderWidth=1024, renderHeight=1024, renderPass='pbr', placements={},
                 lights={**light('sun', [5, 8, 9], 2.3, '#fff1dc', True), **light('sky', [-8, 6, 8], .7, '#dce8ff')})
    args = ('--library', str(out/'library.json'), '--blob-dir', str(out/'blobs'), '--out-dir', str(out), '--software')
    with mcp.Client(str(ROOT/'target/release/scene-cli'), out, *args) as call:
        def draw(name, pos, target, width=1024, height=1024, fov=FOV):
            (out/name).unlink(missing_ok=True)
            call('set_camera', pos=pos, target=target, vertical_fov_deg=fov)
            call('capture_photo', out_path=name, width=width, height=height)
        rows = []
        for file in sorted(kit.glob('*.json')):
            versions = json.loads(file.read_text())
            name = file.stem.split('-', 1)[1]
            call('load_scene', scene=empty)
            for v in versions:
                box = call('import_asset', path=str(kit/v['file']), id=f"{name}-{v['level']}", kind='Environment')['asset']['bounds']
                v['middle'], v['size'] = [(a+b)/2 for a, b in zip(box['min'], box['max'])], [b-a for a, b in zip(box['min'], box['max'])]
            call('add_placement', id='piece', asset_id=f'{name}-0')
            middle, size = versions[0]['middle'], versions[0]['size']
            flat = size[1] < .5
            far = .5*sum(s*s for s in size)**.5/tan(radians(FOV/2))*(.80 if flat else .92)
            look = [.35, .75, .8] if flat else [.62, .30, .9] if 'corner' in name or name == 'sign' else [.45, .22, .9]
            long = sum(x*x for x in look)**.5
            draw(f'{name}.png', [m+x/long*far for m, x in zip(middle, look)], middle)
            rows.append((name, versions))
        with_lods = [r for r in rows if len(r[1]) > 1]
        call('load_scene', scene=dict(empty, lights={k: dict(v, castShadow=False) for k, v in empty['lights'].items()}))
        for i, (name, versions) in enumerate(with_lods):
            for v in versions:
                scale = 2.2/max(v['size'])
                call('add_placement', id=f"{name}-{v['level']}", asset_id=f"{name}-{v['level']}",
                     transform=dict(pos=[(i % 3)*8.6+v['level']*2.7, -(i//3)*2.7-v['size'][1]*scale/2, 0], rot=[.5 if v['size'][1] < .5 else 0, -.45, 0], scale=[scale]*3))
        deep = (len(with_lods)+2)//3
        draw('lods.png', [11.3, -(deep-1)*1.35, 60], [11.3, -(deep-1)*1.35, 0], 2000, 1500, 20.5)
    print(len(rows), 'pictures')


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:3]))
