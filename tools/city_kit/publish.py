"""Put the finished kit on Horrd, each piece with its LODs and a thumbnail. Horrd's own importer cannot attach LODs.

    python3 tools/city_kit/publish.py target/city_kit_final target/city_kit_thumbs            look at the files, send nothing
    python3 tools/city_kit/publish.py target/city_kit_final target/city_kit_thumbs --drafts   save private drafts
    python3 tools/city_kit/publish.py target/city_kit_final target/city_kit_thumbs --submit   send those drafts to the moderators

--submit says the four rights statements of Horrd in your name. Use it only when they are true: https://horrd.com/community/developers
The key comes from HORRD_KEY. Running it again goes on where it stopped.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import time
import urllib.error
import urllib.request

API = 'https://horrd.com/v1/community'
SNAP = 'Part of a modular Latin American street kit on a 3 m grid: metres, Y up, front to +Z, {origin}. Snaps to the other pieces without gaps. {detail}'
WALL, TILE = 'origin at the bottom middle of the wall line', 'origin in the middle of the tile'
# name: (title, category, origin, what it is, tags)
TEXT = {
    'road-straight': ('Worn asphalt road, 6 m', 'environment', TILE, 'Straight two-lane road with polished wheel paths, repairs and worn paint, 6 x 6 m.', ['road', 'asphalt']),
    'road-crossing': ('Worn zebra crossing, 6 m', 'environment', TILE, 'Two-lane road with a crossing whose bars are worn by tyres, 6 x 6 m.', ['road', 'crosswalk']),
    'road-junction': ('Asphalt road junction with manhole, 6 m', 'environment', TILE, 'Middle of a junction with repairs and a cast-iron manhole, 6 x 6 m.', ['road', 'junction', 'manhole']),
    'sidewalk': ('Concrete sidewalk with yellow curb, 3 m', 'environment', TILE, 'Cast slabs with tooled joints and a worn yellow curb, 3 x 3 m.', ['sidewalk', 'curb']),
    'sidewalk-corner': ('Rounded sidewalk corner with ramp, 3 m', 'environment', TILE, 'Curved yellow curb with a grooved ramp of 12 percent and warning tiles, 3 x 3 m.', ['sidewalk', 'ramp', 'corner']),
    'plaza-energy': ('Plaza paving with energy floor, 3 m', 'environment', TILE, 'Old block paving with triangular floor tiles that turn steps into power, 3 x 3 m.', ['plaza', 'pavers', 'near future']),
    'shop-open': ('Open corner shop front, 3 m', 'architecture', WALL, 'Shop opening with the roller shutter up, a glass counter, crates of fruit and hanging papayas.', ['shop', 'bodega', 'facade']),
    'shop-shutter': ('Rusty roller shutter shop front, 3 m', 'architecture', WALL, 'Closed roller shutter with layers of paint, rust and two padlocks.', ['shutter', 'shop', 'facade']),
    'shop-grille': ('Shop window with security grille, 3 m', 'architecture', WALL, 'Window behind a diamond grille with a small serving hatch.', ['grille', 'window', 'facade']),
    'street-door': ('Street door with transom window, 3 m', 'architecture', WALL, 'Green double door with a barred window above, a step and an electricity meter.', ['door', 'facade']),
    'corner-ground': ('Rounded corner shop, ground floor, 3 m', 'architecture', TILE, 'Quarter-round building corner of 3 m radius with a folding steel door.', ['corner', 'art deco', 'facade']),
    'wall-window': ('Painted wall with window, 3 m', 'architecture', WALL, 'Upper floor with a sliding window, a sill and water marks.', ['window', 'facade']),
    'wall-balcony': ('Rounded concrete balcony, 3 m', 'architecture', WALL, 'Solid balcony with round ends, a steel rail and a drain.', ['balcony', 'art deco', 'facade']),
    'wall-side': ('Raw brick side wall with pipes, 3 m', 'architecture', WALL, 'Brick in a concrete frame, left raw, with a drain pipe, a meter box and cables.', ['brick', 'wall', 'pipes']),
    'corner-upper': ('Rounded corner window, upper floor, 3 m', 'architecture', TILE, 'Quarter-round upper floor of 3 m radius with a band of flat panes.', ['corner', 'art deco', 'window']),
    'roof': ('Flat concrete roof, 3 m', 'architecture', TILE, 'Dusty walkable roof slab with cracks and stains, 3 x 3 m.', ['roof', 'concrete']),
    'parapet': ('Roof parapet, 3 m', 'architecture', WALL, 'Roof edge wall of 1.1 m, painted in front and raw brick behind.', ['parapet', 'roof']),
    'parapet-corner': ('Rounded roof parapet with raised middle, 3 m', 'architecture', TILE, 'Quarter-round roof edge wall with a step in the middle.', ['parapet', 'corner', 'roof']),
    'rebar-column': ('Column stub with rusty rebar', 'architecture', 'origin at the foot', 'Concrete stub with four bent ribbed bars and ties, left for the next floor.', ['rebar', 'construction', 'roof']),
    'water-tank': ('Plastic rooftop water tank on brick piers', 'props', 'origin at the foot', 'Black tank of 1,100 litres with pipes and a valve on a 1.5 m stand.', ['water tank', 'roof']),
    'market-stall': ('Street market stall with blue tarp', 'props', 'origin in the middle at the ground', 'Thin steel frame with a sagging tarp, a table and crates of fruit, 3 x 2 m.', ['market', 'stall', 'tarp']),
    'market-counter': ('White tiled market counter, 3 m', 'furniture', 'origin in the middle at the ground', 'Counter with chipped white tiles and a steel top.', ['market', 'counter', 'tiles']),
    'market-roof': ('Steel market hall roof bay, 6 m', 'architecture', 'origin in the middle at the ground', 'Light trusses and corrugated sheets with a clear strip, 6 x 3 m, 4.5 m free below.', ['market', 'truss', 'roof']),
    'sign': ('Vertical light box sign, MERCADO', 'signs', 'origin at the wall, at the bottom', 'Lit sign on two brackets with yellowed faces and one dead tube, 3 m high.', ['sign', 'light box', 'market']),
    'roof-corner': ('Rounded flat roof corner, 3 m', 'architecture', TILE, 'Quarter-round roof slab that closes a round building corner.', ['roof', 'corner']),
}
TAGS = ['modular', 'street kit', 'latin america', 'lima']
HOW = dict(creation_method='ai_assisted', tools=['Blender', 'Claude', 'Python'], sources=[],
           ai_disclosure='Claude wrote the Python and Blender scripts that make the geometry, the textures and this listing, directed and checked by a person. '
                         'Photos were only looked at for reference. None is in the files.')
STATEMENTS = dict(rights=True, cc0=True, understand=True, disclosed=True)


def ask(path, body=None, key=None, again=None):
    headers = {'Authorization': 'Bearer '+key, 'User-Agent': 'city-kit-publish/1'}
    data = None
    if body is not None:
        data, headers['Content-Type'] = json.dumps(body).encode(), 'application/json'
    if again:
        headers['Idempotency-Key'] = again
    for wait in (0, 5, 20, None):
        try:
            with urllib.request.urlopen(urllib.request.Request(API+path, data, headers), timeout=300) as answer:
                return json.load(answer)
        except urllib.error.HTTPError as error:
            text = error.read().decode(errors='replace')[:400]
            if error.code != 429 or wait is None:
                raise SystemExit(f'Horrd says {error.code} to {path}: {text}')
            time.sleep(min(60, int(error.headers.get('Retry-After') or wait or 2)))


def plan(kit, pictures):
    jobs = []
    for file in sorted(kit.glob('*.json')):
        name = file.stem.split('-', 1)[1]
        rows = json.loads(file.read_text())
        title, category, origin, what, tags = TEXT[name]
        detail = f"{rows[0]['triangles']:,} triangles, 2048 px textures"+(', with '+' and '.join(f"{r['triangles']:,}" for r in rows[1:])+' triangles in the LODs.' if rows[1:] else '.')
        picture = pictures/f'{name}.png'
        problems = [f'{r["file"]} is missing' for r in rows if not (kit/r['file']).exists()]
        problems += [] if picture.exists() and picture.stat().st_size <= 4*1024*1024 else ['no thumbnail of at most 4 MB']
        problems += ['the title is too long'] if len(title) > 80 else []
        jobs.append(dict(name=name, rows=rows, picture=picture, problems=problems,
                         about=dict(asset_type='model', title=title, category=category, tags=tags+TAGS, description=f'{what} '+SNAP.format(origin=origin, detail=detail), **HOW)))
    return jobs


def send(key, draft, file, **slot):
    data = file.read_bytes()
    grant = ask(f'/me/assets/{draft}/uploads', dict(slot, bytes=len(data)), key)
    if not grant['url'].startswith('https://') or '.r2.cloudflarestorage.com/' not in grant['url']:
        raise SystemExit('Horrd gave an unexpected address for the upload.')
    # The key never goes to the storage.
    with urllib.request.urlopen(urllib.request.Request(grant['url'], data, method='PUT'), timeout=600):
        pass
    return ask(f"/me/assets/{draft}/uploads/{grant['uploadId']}/complete", {}, key)


def main():
    about = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    about.add_argument('kit', type=Path)
    about.add_argument('pictures', type=Path)
    about.add_argument('--only', nargs='*', default=[])
    about.add_argument('--drafts', action='store_true')
    about.add_argument('--submit', action='store_true')
    a = about.parse_args()
    jobs = [j for j in plan(a.kit, a.pictures) if not a.only or j['name'] in a.only]
    for j in jobs:
        print(f"{j['about']['title']}: {len(j['rows'])} files, {sum(r['bytes'] for r in j['rows'])/1e6:.1f} MB", *j['problems'], sep='. ')
    print(len(jobs), 'listings,', sum(len(j['rows']) for j in jobs), 'GLB files')
    if any(j['problems'] for j in jobs):
        raise SystemExit('Fix the problems first.')
    if not (a.drafts or a.submit):
        return
    key = os.environ['HORRD_KEY']
    mine = {i['sha256']: i for i in ask('/me/import', key=key)['items'] if i.get('sha256')}
    for j in jobs:
        file = a.kit/j['rows'][0]['file']
        sha = hashlib.sha256(file.read_bytes()).hexdigest()
        old = mine.get(sha)
        if not old and not a.drafts:
            print(j['name'], 'has no draft')
            continue
        draft = ask(f"/me/assets/{old['id']}", key=key) if old else ask('/me/assets', j['about'], key, 'city-kit-'+sha)
        if draft['status'] != 'draft':
            print(j['name'], draft['id'], draft['status'])
            continue
        if a.drafts:
            have = {f['slot'] for f in draft.get('files', ())}
            if 'primary' not in have:
                send(key, draft['id'], file, kind='model', slot='primary', format='glb')
            for r in j['rows'][1:]:
                if f"lod{r['level']}" not in have:
                    send(key, draft['id'], a.kit/r['file'], kind='lod', slot=f"lod{r['level']}", format='glb')
            if not draft.get('thumbnail'):
                send(key, draft['id'], j['picture'], kind='thumbnail', slot='thumbnail', format='png')
        draft = ask(f"/me/assets/{draft['id']}", key=key)
        if a.submit:
            if draft['missing']:
                print(j['name'], draft['id'], 'is not complete:', draft['missing'])
                continue
            draft = ask(f"/me/assets/{draft['id']}/submit", dict(declarations=STATEMENTS), key)
        print(j['name'], draft['id'], draft['status'], 'https://horrd.com/community/edit/'+draft['id'])


if __name__ == '__main__':
    main()
