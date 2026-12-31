"""The whole repair with the real Blender 4.5 LTS and the real scene-cli, for a person to run. CI uses fake_adapter.py instead.

From the `tools` folder: python3 -m repair.check_blender OUT --blender "blender --background --factory-startup --disable-autoexec --python-exit-code 1 --python"
or with the `bpy` package:  python3 -m repair.check_blender OUT --blender python3.11
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil

from verification import mcp

ROOT = Path(__file__).resolve().parents[2]
MODEL = ROOT/'tests/assets/models/creatures/winged_loose.glb'
ADAPTER = ROOT/'tools/repair/blender_adapter.py'


def program(args, out, adapter):
    library = out/'library.json'
    library.write_text('{"schemaVersion": 2, "assets": []}\n')
    # A Blender program needs `--` before the arguments of a script.
    end = ' --' if '--python' in args.blender.split() else ''
    # It starts in the folder of the job, so a path from here would lead nowhere.
    first, *others = args.blender.split()
    blender = ' '.join([str(Path(shutil.which(first) or first).absolute()), *others])
    return mcp.Client(args.program.resolve(), out, '--library', str(library), '--software', '--out-dir', str(out/'pictures'), '--blob-dir', str(out/'blobs'), '--repair-command', f'{blender} {adapter}{end}')


def start(call, model):
    plan = call('plan_rig', path=str(model))
    print(next(line for line in plan['text'].splitlines() if line.startswith('repair')))
    return call('start_rig_repair', path=str(model), plan_id=plan['planId'], module='wing.L.0')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--blender', required=True)
    parser.add_argument('--program', type=Path, default=ROOT/'target/debug/scene-cli')
    parser.add_argument('--model', type=Path, default=MODEL, help='another model whose left wing hangs on nothing')
    args = parser.parse_args()
    model = args.model.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    before = hashlib.sha256(model.read_bytes()).hexdigest()
    with program(args, out, ADAPTER) as call:
        job = start(call, model)
        run = call('run_rig_repair', job_id=job['jobId'], changes=job['proposal']['changes'])
        report = run['report']
        assert report['passed'], report['problems']
        print(run['adapter']['program'], json.dumps({k: report[k] for k in ('vertices', 'faces', 'restVertexM', 'animatedVertexM', 'jointM', 'clips')}))
        print('previews', *run['previews'])
        made = call('finish_rig_repair', job_id=job['jobId'], action='import', code=run['code'], id='WINGED')
        names = [m['id'] for m in made['asset']['modules']['modules'] if m['status'] == 'supported' and m['kind'] == 'wing']
        assert names == ['wing.L.0', 'wing.R.0'], names
        # The asset comes from its own copy.
        for name in ('before.png', 'after.png'):
            (out/name).write_bytes((Path(job['folder'])/name).read_bytes())
        call('finish_rig_repair', job_id=job['jobId'], action='discard')
        assert Path(made['asset']['sourceUri']).is_file()
    # Blender's usual way to read bones turns their axes, which would turn every pose. The comparison has to notice.
    usual = out/'usual_adapter.py'
    usual.write_text(ADAPTER.read_text().replace("bone_heuristic='BLENDER'", "bone_heuristic='TEMPERANCE'"))
    assert usual.read_text() != ADAPTER.read_text()
    with program(args, out, usual) as call:
        assets = call('list_assets')
        job = start(call, model)
        run = call('run_rig_repair', job_id=job['jobId'], changes=job['proposal']['changes'])
        assert not run['report']['passed'] and 'code' in run and run['code'] is None
        print('refused:', run['report']['problems'][0], f"and {len(run['report']['problems'])-1} more")
        try:
            call('finish_rig_repair', job_id=job['jobId'], action='import', code='x')
            raise SystemExit('a refused repair was imported')
        except RuntimeError as e:
            assert 'notReady' in str(e)
        call('finish_rig_repair', job_id=job['jobId'], action='discard')
        assert call('list_assets') == assets and not Path(job['folder']).exists()
    assert hashlib.sha256(model.read_bytes()).hexdigest() == before
    print('the source is as it was')


if __name__ == '__main__':
    main()
