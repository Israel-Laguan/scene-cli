"""Stands in for a repair program in the tests, with nothing but Python: python3 fake_adapter.py MODE job.json

`good` makes the change right in the file. The other modes do what a program must not get away with.
"""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time


def read(path):
    data = path.read_bytes()
    size, = struct.unpack_from('<I', data, 12)
    return json.loads(data[20:20+size]), bytearray(data[20+size:])


def write(path, doc, rest):
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' '*(-len(text) % 4)
    path.write_bytes(struct.pack('<III', 0x46546c67, 2, 20+len(text)+len(rest))+struct.pack('<II', len(text), 0x4e4f534a)+text+rest)


def place(doc, i):
    """Where a node is, in files whose nodes at rest only move."""
    parents = {c: k for k, n in enumerate(doc['nodes']) for c in n.get('children', [])}
    at = [0, 0, 0]
    while i is not None:
        at = [a+b for a, b in zip(at, doc['nodes'][i].get('translation', [0, 0, 0]))]
        i = parents.get(i)
    return at


def attach(doc, joint, parent, keep=True):
    names = [n.get('name') for n in doc['nodes']]
    child, above = names.index(joint), names.index(parent)
    here, there = place(doc, child), place(doc, above)
    for holder in [*doc['nodes'], doc['scenes'][0]]:
        key = 'children' if 'children' in holder else 'nodes'
        if child in holder.get(key, []):
            holder[key].remove(child)
            if not holder[key]:
                del holder[key]
    doc['nodes'][above].setdefault('children', []).append(child)
    if keep:
        doc['nodes'][child]['translation'] = [a-b for a, b in zip(here, there)]


def main():
    mode, job = sys.argv[1], json.loads(Path(sys.argv[2]).read_text())
    if mode == 'slow':
        # With a program of its own, which has to end too.
        child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])
        Path('child.part').write_text(str(child.pid))
        Path('child.part').rename('child.pid')
        time.sleep(60)
    if mode == 'crash':
        print('no more memory')
        raise SystemExit(3)
    if mode == 'nothing':
        return
    doc, rest = read(Path(job['source']))
    names = [n.get('name') for n in doc['nodes']]
    out = Path(job['output'])
    for change in job['changes']:
        attach(doc, change['joint'], change['parent'], keep=mode != 'moved')
    if mode == 'link':
        outside = Path('..')/'outside.glb'
        write(outside, doc, rest)
        return out.symlink_to(outside)
    if mode == 'unchanged':
        doc, rest = read(Path(job['source']))
    if mode == 'renamed':
        doc['nodes'][names.index('RightHand')]['name'] = 'Wing_X'
    if mode == 'clip':
        doc['animations'][0]['channels'].pop(0)
    if mode == 'colour':
        doc['materials'][0]['pbrMetallicRoughness']['baseColorFactor'] = [1, 0, 0, 1]
    if mode == 'metal':
        doc['materials'][0]['pbrMetallicRoughness']['metallicFactor'] = 1
    if mode == 'flat':
        view = doc['bufferViews'][doc['accessors'][doc['meshes'][0]['primitives'][0]['indices']]['bufferView']]
        # After the length and the kind of the second chunk.
        start = 8+view.get('byteOffset', 0)
        rest[start:start+view['byteLength']] = bytes(view['byteLength'])
    if mode == 'source':
        Path(job['source']).write_bytes(b'x')
    write(out, doc, rest)
    if mode == 'garbage':
        out.write_bytes(b'glTF nothing')
    Path('adapter.json').write_text(json.dumps(dict(version=1, program='fake', done=[f"{c['joint']} hangs on {c['parent']}" for c in job['changes']], home=os.environ.get('HOME'), environment=sorted(os.environ))))


if __name__ == '__main__':
    main()
