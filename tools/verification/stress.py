"""Put many models through the real scene-cli and say what breaks.

Run from the `tools` folder: python3 -m verification.stress ../target/stress MODEL_OR_FOLDER...

Each model is imported, placed and, with --pictures, drawn. Then damaged copies, a crowd, undo, and a save with a restart.
It exits with 1 if the program stops, hangs or does something wrong. A model that is refused with a reason is not a failure.
"""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import random
import shutil
import sys
import threading
import time

from verification import mcp

ROOT = Path(__file__).resolve().parents[2]
SCENE = dict(schemaVersion=2, id='stress', name='Stress', fps=24, renderWidth=480, renderHeight=270, renderPass='pbr', placements={})


class Program:
    """scene-cli, started again after it stops or takes longer than `limit` seconds over one call."""
    def __init__(self, program, out, limit, *args):
        self.start = lambda: mcp.Client(program, out, *args)
        self.limit, self.client, self.slowest = limit, self.start(), Counter()

    def __call__(self, tool, **arguments):
        """The answer and None, or None and why there is none: `refused: ...`, `stopped` or `hung`."""
        late = threading.Event()

        def kill():
            late.set()
            self.client.program.kill()
        timer, began = threading.Timer(self.limit, kill), time.monotonic()
        timer.start()
        try:
            return self.client(tool, **arguments), None
        except (RuntimeError, OSError) as error:
            timer.cancel()
            if self.client.program.poll() is None and not late.is_set() and not str(error).startswith('scene-cli stopped'):
                return None, f'refused: {error}'
            self.close()
            self.client = self.start()
            return None, 'hung' if late.is_set() else 'stopped'
        finally:
            timer.cancel()
            self.slowest[tool] = max(self.slowest[tool], time.monotonic()-began)

    def close(self):
        try:
            self.client.__exit__(RuntimeError)
        except OSError:
            pass


def models(paths):
    found = []
    for path in map(Path, paths):
        found += sorted(p for p in path.rglob('*') if p.suffix.lower() in ('.glb', '.gltf')) if path.is_dir() else [path]
    return [p.resolve() for p in found]


def damaged(data, seed):
    """Copies of a GLB, each broken in one way."""
    rng = random.Random(seed)
    yield 'empty', b''
    yield 'header only', data[:12]
    yield 'half', data[:len(data)//2]
    yield 'last byte missing', data[:-1]
    size = int.from_bytes(data[12:16], 'little')
    for i in range(4):
        broken = bytearray(data)
        for _ in range(8):
            broken[rng.randrange(20, 20+size)] = rng.randrange(32, 127)
        yield f'JSON {i}', bytes(broken)
    for i in range(2):
        broken = bytearray(data)
        for _ in range(64):
            broken[rng.randrange(min(28+size, len(data)-1), len(data))] = rng.randrange(256)
        yield f'buffer {i}', bytes(broken)


def finite(value):
    if isinstance(value, dict):
        return all(map(finite, value.values()))
    if isinstance(value, list):
        return all(map(finite, value))
    return not isinstance(value, float) or math.isfinite(value)


def run(program, out, paths, pictures=False, crowd=200, limit=60, seed=1):
    out = Path(out).resolve()
    if out.exists() and any(out.iterdir()) and not (out/'report.json').exists():
        raise SystemExit(f'{out} has files that are not from this program. Choose another folder.')
    shutil.rmtree(out, ignore_errors=True)
    (out/'damaged').mkdir(parents=True)
    (out/'library.json').write_text('[]')
    args = ('--library', str(out/'library.json'), '--blob-dir', str(out/'blobs'), '--out-dir', str(out/'pictures'), '--software')
    call = Program(program, out, limit, *args)
    failures, rows, good = [], [], []

    def ask(what, tool, **arguments):
        answer, problem = call(tool, **arguments)
        if problem in ('hung', 'stopped'):
            failures.append(f'{what}: {tool} {problem}')
        return answer, problem

    def must(what, tool, **arguments):
        answer, problem = ask(what, tool, **arguments)
        if problem and problem not in ('hung', 'stopped'):
            failures.append(f'{what}: {tool} {problem}')
        return answer

    def fresh():
        must('scene', 'load_scene', scene=SCENE)

    try:
        for i, path in enumerate(paths):
            fresh()
            row = dict(model=str(path), bytes=path.stat().st_size if path.exists() else 0)
            rows.append(row)
            began = time.monotonic()
            answer, problem = ask(path.name, 'import_asset', path=str(path), id=f'M{i}')
            row['importSeconds'] = round(time.monotonic()-began, 3)
            if problem:
                row['result'] = problem
                continue
            row['result'] = 'imported'
            bounds = answer['asset'].get('bounds')
            row['size'] = bounds and [round(b-a, 3) for a, b in zip(bounds['min'], bounds['max'])]
            if not finite(answer):
                failures.append(f'{path.name}: a number is not finite')
            report, _ = ask(path.name, 'inspect_model', path=str(path))
            row['warnings'] = report and report.get('warnings')
            if must(path.name, 'add_placement', id='one', asset_id=f'M{i}') is None:
                continue
            good.append(f'M{i}')
            if pictures:
                side = max(row['size'] or [1]) or 1
                middle = [(a+b)/2 for a, b in zip(bounds['min'], bounds['max'])] if bounds else [0, 0, 0]
                must(path.name, 'set_camera', pos=[middle[0]+side, middle[1]+side*.7, middle[2]+side*1.6], target=middle)
                began = time.monotonic()
                if must(path.name, 'capture_photo', out_path=f'{i:03}-{path.stem}.png', width=480, height=270):
                    row['pictureSeconds'] = round(time.monotonic()-began, 3)

        broken = Counter()
        for path in [p for p in paths if p.suffix.lower() == '.glb' and p.exists()][:10]:
            for what, data in damaged(path.read_bytes(), seed):
                file = out/'damaged'/f'{path.stem}-{what.replace(" ", "-")}.glb'
                file.write_bytes(data)
                _, problem = ask(f'{path.name}, {what}', 'import_asset', path=str(file), id='BROKEN')
                broken[problem.split(':')[0] if problem else 'imported'] += 1
                if problem not in ('hung', 'stopped'):
                    file.unlink()

        placed = {}
        if good:
            fresh()
            wide = math.ceil(math.sqrt(crowd))
            for n in range(crowd):
                where = [n % wide*2, 0, n//wide*2]
                if must(f'crowd {n}', 'add_placement', id=f'p{n}', asset_id=good[n % len(good)], transform=dict(pos=where)) is not None:
                    placed[f'p{n}'] = where
            steps = min(50, len(placed))
            for tool in ('undo', 'redo'):
                for _ in range(steps):
                    must('crowd', tool)
            if pictures:
                must('crowd', 'set_camera', pos=[-wide*.6, wide*.9, -wide*.6], target=[wide, 0, wide])
                must('crowd', 'capture_photo', out_path='crowd.png', width=960, height=540)
            must('crowd', 'save_scene', path=str(out/'crowd.json'))
            call.close()
            call.client = call.start()
            must('restart', 'load_scene', path=str(out/'crowd.json'))
            after = (must('restart', 'get_scene') or {})
            after = after.get('scene', after).get('placements', {})
            if {k: v['transform']['pos'] for k, v in after.items()} != placed:
                failures.append(f'restart: {len(after)} placements came back of {len(placed)}, or in other places')
    finally:
        call.close()
    report = dict(models=rows, damaged=broken, crowd=len(placed), slowestSeconds={k: round(v, 3) for k, v in call.slowest.most_common()}, failures=failures)
    (out/'report.json').write_text(json.dumps(report, indent=1)+'\n')
    return report


def main():
    about = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    about.add_argument('out', type=Path, help='a folder for the report; an earlier report there is replaced')
    about.add_argument('models', nargs='+', help='GLB or glTF files, or folders of them')
    about.add_argument('--program', default=str(ROOT/'target/release/scene-cli'))
    about.add_argument('--pictures', action='store_true', help='draw each model and the crowd; needs Vulkan')
    about.add_argument('--crowd', type=int, default=200, help='placements in one scene')
    about.add_argument('--limit', type=float, default=60, help='seconds that one call may take')
    about.add_argument('--seed', type=int, default=1, help='for the damaged copies')
    a = about.parse_args()
    paths = models(a.models)
    if not paths:
        about.error('no .glb or .gltf found')
    report = run(a.program, a.out, paths, a.pictures, a.crowd, a.limit, a.seed)
    for row in report['models']:
        print(f"{Path(row['model']).name}: {row['result']}, {row['importSeconds']} s, size {row.get('size')}")
    print('Damaged copies:', dict(report['damaged']))
    print('Crowd:', report['crowd'])
    print('Slowest calls:', dict(list(report['slowestSeconds'].items())[:5]))
    for failure in report['failures']:
        print('FAILED', failure)
    print(f"{len(report['failures'])} failures. Report: {a.out/'report.json'}")
    sys.exit(bool(report['failures']))


if __name__ == '__main__':
    main()
