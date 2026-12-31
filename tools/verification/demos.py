"""Replay the ten demo scenes of Il Teatrino in scene-cli.

Run from the `tools` folder:

python3 -m verification.demos scenes [--check]              Write the scenes to tests/migration, or compare them with what is there
python3 -m verification.demos models OUT [--pack PACK]      Put the avatars, their clips and the props of the scenes together in OUT
python3 -m verification.demos capture OUT [NAME ...]        Play them in the real program over MCP. A sheet of each goes to OUT/sheets
python3 -m verification.demos replay OUT [NAME ...]         Load, edit, undo, save and restart: the pictures have to stay the same
python3 -m verification.demos source OUT --checkout FOLDER  Play them in a checkout of Il Teatrino, and write what the tests compare with

`scenes` needs no download, and `replay --stand-in` plays one avatar of this repository in place of all actors. The rest needs the avatars of Microsoft Rocketbox (MIT), which tools/import/README.md converts.
`source` changes its checkout, so give it a clone of its own. No model goes to Git.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'import'))
from generators import props  # noqa: E402
from rocketbox.gltf import load_asset, read_accessor, write_glb  # noqa: E402
from verification import mcp  # noqa: E402
from verification.demo_scenes import ARM, DEMOS, FAMILY, MANIFEST, ROOT, SCENES, SIZE, clip_name, files  # noqa: E402

PACK = ROOT/'target/models/rocketbox/v2'
STAND_IN = ROOT/'tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb'
PLACES = ROOT/'tests/migration/places'
PROPS = dict(BATON='canonical/prop_baton.glb', PHONE='rocketbox/acting_phone.glb')
# Clips that walk have a second animation without the way.
IN_PLACE = ('walk',)


def add_view(doc, blob, data):
    blob += bytes(-len(blob) % 4)
    doc['bufferViews'].append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data)))
    blob += data
    return len(doc['bufferViews'])-1


def add_floats(doc, blob, values, kind):
    values = np.ascontiguousarray(values, '<f4')
    accessor = dict(bufferView=add_view(doc, blob, values.tobytes()), componentType=5126, count=len(values), type=kind)
    if kind == 'SCALAR':
        accessor |= dict(min=[float(values.min())], max=[float(values.max())])
    doc['accessors'].append(accessor)
    return len(doc['accessors'])-1


def add_clip(doc, blob, name, tracks):
    """`tracks` are (node name, path, seconds, values)."""
    nodes = {n.get('name'): i for i, n in enumerate(doc['nodes'])}
    clip = dict(name=name, channels=[], samplers=[])
    times = {}
    for node, path, seconds, values in tracks:
        key = seconds.tobytes()
        if key not in times:
            times[key] = add_floats(doc, blob, seconds, 'SCALAR')
        clip['channels'].append(dict(sampler=len(clip['samplers']), target=dict(node=nodes[node], path=path)))
        clip['samplers'].append(dict(input=times[key], output=add_floats(doc, blob, values, f'VEC{values.shape[1]}'), interpolation='LINEAR'))
    doc['animations'].append(clip)


def tracks_of(path, animation=0):
    doc, blob, _ = load_asset(path)
    clip = doc['animations'][animation]
    out = []
    for c in clip['channels']:
        s = clip['samplers'][c['sampler']]
        assert s.get('interpolation', 'LINEAR') == 'LINEAR', path
        out.append((doc['nodes'][c['target']['node']]['name'], c['target']['path'], read_accessor(doc, blob, s['input']).astype('<f4'), read_accessor(doc, blob, s['output'])))
    return out


def end_of(tracks):
    return max(t[2][-1] for t in tracks)


def again(track, length, until):
    """The keys of a clip that starts again and again, up to `until` seconds."""
    node, path, seconds, values = track
    seconds, values = [seconds], [values]
    while (start := len(seconds)*length) < until:
        # The last key of a round is just before the first key of the next.
        seconds[-1] = np.minimum(seconds[-1], np.nextafter(np.float32(start), np.float32(0)))
        seconds.append((track[2]+start).astype('<f4'))
        values.append(track[3])
    return node, path, np.concatenate(seconds), np.concatenate(values)


def layered(under, over, until):
    """The clip `over` on the right arm, and `under` everywhere else. Both start again when they end."""
    arm = set(ARM.split(','))
    if missing := arm-{t[0] for t in over}:
        raise ValueError(f'The clip on top does not move {sorted(missing)}')
    parts = [(under, lambda node: node not in arm), (over, lambda node: node in arm)]
    return [again(t, end_of(clip), until) for clip, wanted in parts for t in clip if wanted(t[0])]


def build_models(out, pack):
    """A model for each asset of the scenes, with the clips that they play. Returns the files by asset."""
    models = out/'models'
    models.mkdir(parents=True, exist_ok=True)
    props.build(models)
    files = {k: models/v for k, v in PROPS.items()}
    wanted = {}
    for demo in DEMOS.values():
        for a in demo['actors']:
            wanted.setdefault(a['avatar'], {})[clip_name(a)] = a
    for avatar, clips in wanted.items():
        source = pack/f'{avatar}.mid.glb'
        if not source.exists():
            raise SystemExit(f'{source} is missing. tools/import/README.md says how to make it')
        doc, blob, _ = load_asset(source)
        blob = bytearray(blob)
        for name, a in sorted(clips.items()):
            def read(clip):
                return tracks_of(pack/FAMILY[avatar]/f'{clip}.glb', int(clip in IN_PLACE))
            tracks = read(a['clip'])
            if a['layer']:
                tracks = layered(tracks, read(a['layer']), a['seconds'][1]+1)
            add_clip(doc, blob, name, tracks)
        doc['buffers'][0]['byteLength'] = len(blob)+-len(blob) % 4
        for image in doc.get('images', []):
            shutil.copy(pack/image['uri'], models/image['uri'])
        files[avatar] = models/f'{avatar}.glb'
        write_glb(files[avatar], doc, bytes(blob))
    for credit in ('CREDITS.md', 'LICENSE-ROCKETBOX.md'):
        if (pack/credit).exists():
            shutil.copy(pack/credit, models/credit)
    (out/'models.json').write_text(json.dumps({k: str(v) for k, v in files.items()}, indent=1)+'\n')
    return files


def scenes(check):
    wrong = []
    for path, text in files().items():
        if not check:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        elif not path.exists() or path.read_text() != text:
            wrong.append(str(path.relative_to(ROOT)))
    if wrong:
        raise SystemExit(f'Not as the table says: {", ".join(wrong)}. Run `python3 -m verification.demos scenes`')
    print(f'{len(DEMOS)} scenes', 'are as the table says' if check else 'written')


def program_of(program, out, blobs):
    library = out/'library.json'
    library.write_text('{"schemaVersion": 2, "assets": []}\n')
    return mcp.Client(program, out, '--library', str(library), '--software', '--out-dir', str(out/'pictures'), '--blob-dir', str(blobs))


def with_stand_in(scene, playing):
    """The scene with the avatar of this repository and its own clip for every actor."""
    clip = tracks_of(STAND_IN)
    name = load_asset(STAND_IN)[0]['animations'][0]['name']
    poses = {k: dict(v, sourceClip=name) for own in scene.pop('poseOverrides', {}).values() for k, v in own.items()}
    for who, play in playing.items():
        actor = scene['placements'][who]
        actor['assetId'] = STAND_IN.stem
        if actor['poseOrAnim'] not in poses:
            actor['poseOrAnim'] = name
        for end, sec in zip(('start', 'end'), play['seconds']):
            scene['cuts'][0][end]['placements'][who]['animTimeSec'] = sec+play['phase']*float(end_of(clip))
    if poses:
        scene['poseOverrides'] = {STAND_IN.stem: poses}
    return scene


def replay(out, names, program, stand_in):
    """What a person does with a scene must never change its pictures: edit and undo, save, and open it in a new process."""
    out.mkdir(parents=True, exist_ok=True)
    if stand_in:
        props.build(out/'models')
        models = {k: str(out/'models'/v) for k, v in PROPS.items()} | {STAND_IN.stem: str(STAND_IN)}
    else:
        models = json.loads((out/'models.json').read_text())
    about = json.loads(MANIFEST.read_text())
    saved, pictures = {}, {}
    # An empty store, because the program finds earlier imports in it.
    blobs = out/'replay-blobs'
    shutil.rmtree(blobs, ignore_errors=True)

    def shot(call, name, row):
        frame = about[name]['frames'][3]
        got = call('capture_still', cut_id=name, frame=frame, width=SIZE//4, height=SIZE//4, path_only=True, out_path=f'replay-{name}-{row}.png')
        if problems := {k: got[k] for k in ('warnings', 'scoreNotPlayed') if got.get(k)}:
            raise SystemExit(f'{name}: {json.dumps(problems)}')
        return got['sha256']

    with program_of(program, out, blobs) as call:
        scenes = {name: json.loads((SCENES/f'{name}.json').read_text()) for name in names}
        if stand_in:
            scenes = {name: with_stand_in(scene, about[name]['playing']) for name, scene in scenes.items()}
        # Without its models, a scene opens and says what is missing.
        call('load_scene', scene=scenes[names[0]])
        lost = {p['assetId'] for p in scenes[names[0]]['placements'].values()}
        try:
            told = json.dumps(call('capture_still', cut_id=names[0], frame=0, width=64, height=64, path_only=True, out_path='missing.png').get('warnings', []))
        except RuntimeError as e:
            told = str(e)
        if unsaid := [a for a in lost if a not in told]:
            raise SystemExit(f'Nobody says that {unsaid} is missing: {told}')
        for asset, path in models.items():
            call('import_asset', path=path, id=asset)
        for name, scene in scenes.items():
            call('load_scene', scene=scene)
            pictures[name] = shot(call, name, 'first')
            call('edit_score', placement_id='Actor0', cut_id=name, edits=[dict(op='expressions', mix=dict(angry=1), frame=about[name]['frames'][3])])
            if shot(call, name, 'edited') == pictures[name]:
                raise SystemExit(f'{name}: an edit changes nothing')
            call('undo')
            if shot(call, name, 'undone') != pictures[name]:
                raise SystemExit(f'{name}: undo does not bring the picture back')
            saved[name] = out/f'replay-{name}.json'
            # The program never replaces a file that it did not open.
            saved[name].unlink(missing_ok=True)
            call('save_scene', path=str(saved[name]))
    # One process for all, and each scene comes from its file.
    with program_of(program, out, blobs) as call:
        for name in names:
            call('load_scene', path=str(saved[name]))
            if shot(call, name, 'restart') != pictures[name]:
                raise SystemExit(f'{name}: another picture after a restart')
    print(f'{len(names)} scenes stay the same after edit and undo, save and restart')


def capture(out, names, program):
    """The clip alone above the same frames with acting."""
    from PIL import Image, ImageDraw, ImageFont
    models = json.loads((out/'models.json').read_text())
    about = json.loads(MANIFEST.read_text())
    (out/'sheets').mkdir(exist_ok=True)
    report = {}
    with program_of(program, out, out/'blobs') as call:
        for asset in {m for n in names for m in about[n]['models']}:
            call('import_asset', path=models[asset], id=asset)
        for name in names:
            demo = about[name]
            call('load_scene', scene=json.loads((SCENES/f'{name}.json').read_text()))
            found, pictures = {}, {}
            for row in ('acting', 'clip'):
                if row == 'clip':
                    for who in demo['playing']:
                        call('update_placement', id=who, score=None)
                    if 'Prop' in json.loads((SCENES/f'{name}.json').read_text())['placements']:
                        call('update_placement', id='Prop', visible=False)
                for frame in demo['frames']:
                    # Twice the size, because pictures have no antialiasing.
                    got = call('capture_still', cut_id=name, frame=frame, width=SIZE*2, height=SIZE*2, path_only=True, out_path=f'{name}-{row}-{frame}.png')
                    pictures[row, frame] = got['path']
                    if problems := {k: got[k] for k in ('warnings', 'scoreNotPlayed') if got.get(k)}:
                        found[f'{row} {frame}'] = problems
            report[name] = found
            sheet = Image.new('RGB', (SIZE//2*len(demo['frames']), 32+2*(SIZE//2)), '#141922')
            ImageDraw.Draw(sheet).text((8, 8), demo['title'], fill='#ffffff', font=ImageFont.load_default(16))
            for (row, frame), path in pictures.items():
                with Image.open(path) as picture:
                    at = demo['frames'].index(frame)*(SIZE//2), 32+(row == 'acting')*(SIZE//2)
                    sheet.paste(picture.convert('RGB').resize((SIZE//2, SIZE//2), Image.Resampling.LANCZOS), at)
            sheet.save(out/'sheets'/f'{name}.png')
            print(name, 'no problems' if not found else json.dumps(found), flush=True)
    (out/'report.json').write_text(json.dumps(report, indent=1)+'\n')


def player_jobs(assets, stand_in):
    """The scenes for source_player.rs. Files are relative to `assets`, where links to the models are made."""
    def link(path, name):
        to = assets/name
        to.parent.mkdir(parents=True, exist_ok=True)
        if not to.exists():
            to.symlink_to(Path(path).resolve())
        return name
    jobs = {}
    for name, demo in DEMOS.items():
        actors = []
        for a in demo['actors']:
            if stand_in:
                clip, layer = f'models/{STAND_IN.name}#Animation0', ''
                file = clip.split('#')[0]
            else:
                def path(clip):
                    return f"models/rocketbox/v2/{FAMILY[a['avatar']]}/{clip}.glb#Animation{int(clip in IN_PLACE)}"
                file, clip, layer = f"models/rocketbox/v2/{a['avatar']}.mid.glb", path(a['clip']), path(a['layer']) if a['layer'] else ''
            actors.append(dict(a, file=file, clip=clip, layer=layer, mask=ARM if layer else ''))
        jobs[name] = dict(name=name, length=demo['length'], frames=demo['frames'], fov=demo['fov'], eye=demo['eye'], endEye=demo.get('end_eye', demo['eye']),
                          target=demo['target'], endTarget=demo.get('end_target', demo['target']), sign=demo.get('sign'), actors=actors)
    if stand_in:
        for file in STAND_IN.parent.iterdir():
            link(file, f'models/{file.name}')
    return jobs


def rounded(v):
    if isinstance(v, dict):
        return {k: rounded(x) for k, x in v.items()}
    if isinstance(v, list):
        return [rounded(x) for x in v]
    return round(v, 5)+0. if isinstance(v, float) else v


def source(out, checkout, pack):
    here = Path(__file__).parent
    commit = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=checkout, check=True, capture_output=True, text=True).stdout.strip()
    shutil.copy(here/'source_player.rs', checkout/'src/performance/source_player.rs')
    host = checkout/'src/performance.rs'
    if 'mod source_player;' not in host.read_text():
        host.write_text(host.read_text()+'\n#[cfg(test)]\nmod source_player;\n')
    for kind in ('stand-in', 'avatars'):
        assets = out/'source'/kind
        shutil.rmtree(assets, ignore_errors=True)
        (assets/'models/rocketbox').mkdir(parents=True)
        props.build(assets/'models')
        if kind == 'avatars':
            (assets/'models/rocketbox/v2').symlink_to(pack.resolve())
        jobs, found = assets/'jobs.json', assets/'found.json'
        jobs.write_text(json.dumps(player_jobs(assets, kind == 'stand-in')))
        env = dict(os.environ, DEMOS=str(jobs), DEMOS_OUT=str(found), DEMOS_ASSETS=str(assets))
        subprocess.run(['cargo', 'test', '--locked', '--lib', 'performance::source_player::dump', '--', '--exact', '--ignored'], cwd=checkout, env=env, check=True)
        folder = PLACES/kind
        folder.mkdir(parents=True, exist_ok=True)
        for name, frames in json.loads(found.read_text()).items():
            doc = dict(source=f'Il Teatrino {commit}, played by tools/verification/source_player.rs', frames=rounded(frames))
            (folder/f'{name}.json').write_text(json.dumps(doc, separators=(',', ':'))+'\n')
        print(kind, 'written to', folder.relative_to(ROOT))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('scenes').add_argument('--check', action='store_true')
    for name in ('models', 'capture', 'replay', 'source'):
        p = commands.add_parser(name)
        p.add_argument('out', type=Path)
        if name in ('models', 'source'):
            p.add_argument('--pack', type=Path, default=PACK)
        else:
            p.add_argument('names', nargs='*', metavar='NAME')
            p.add_argument('--program', type=Path, default=ROOT/'target/debug/scene-cli')
        if name == 'replay':
            p.add_argument('--stand-in', action='store_true')
        if name == 'source':
            p.add_argument('--checkout', type=Path, required=True)
    args = parser.parse_args()
    if args.command == 'scenes':
        return scenes(args.check)
    out = args.out.resolve()
    if args.command == 'models':
        print(json.dumps({k: str(v) for k, v in build_models(out, args.pack).items()}, indent=1))
    elif args.command == 'source':
        source(out, args.checkout.resolve(), args.pack)
    else:
        if unknown := set(args.names)-set(DEMOS):
            raise SystemExit(f'No demo {", ".join(sorted(unknown))}. There are {", ".join(DEMOS)}')
        names, program = args.names or list(DEMOS), args.program.resolve()
        capture(out, names, program) if args.command == 'capture' else replay(out, names, program, args.stand_in)


if __name__ == '__main__':
    main()
