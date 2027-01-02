# The main square on the map

The Plaza Mayor of Vieja Las Flores, built at its real place on [the map](../las_flores_map/README.md): 130 m east of the last stop of Línea 1 and 40 m west of the Río de las Flores. It joins the [station scene](../usd_city/README.md), the [kit of the old squares](../square_kit/README.md), and the ground, river and roads of the map as far as the Andes.

Stage (sx, sy, sz) is map (22507 + sx, 33 + sy, -7510 + sz), the same axes as the station scene. x is east, y is up and z is south. The middle of the square is at stage (256, 0, 75).

| File | What it does |
|---|---|
| `place.py` | Puts every piece in its place, and samples the ground of the map. It writes `place.npz` and `place.json` |
| `stage.py` | Writes `plaza.usda` with its assets. Textures with the same bytes are stored once |
| `picture.py` | Draws five views with Blender: `arrival`, `on-foot`, `air`, `river`, `plan` |

The plan of the square and the blocks round it is in [`town.py`](../square_kit/town.py).

```bash
target/venv/bin/python tools/plaza/place.py target/plaza_stage
```

```bash
target/venv/bin/python tools/plaza/stage.py target/plaza_stage
```

```bash
python tools/plaza/picture.py target/plaza_stage target/plaza_pictures arrival
```

`place.py` needs `target/usd_city_stage/assets.json` and the GLB files of the kits for streets, old squares and plants. `picture.py` needs bpy and up to 10 GB of memory, so draw one view at a time.

## The stage

`plaza.usda` has three `PointInstancer`s: `Terminal` is the station scene, `Square` the square with its blocks, and `Town` the rest: the bridge, the raised track, houses for 640 m round and the plants. `Land`, `River` and the roads are meshes. Houses of `Town` are the versions for a distance, so walk only in the first two.

## Limits

- No people, and nothing moves.
- The houses beyond the blocks are placed by chance along a grid. The map has no single houses there.
- The far ground has points 400 m apart.
