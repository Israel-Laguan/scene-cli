# The kit of the old squares

51 pieces for the town squares of Las Flores 2077: churches, the square itself, the fronts round it, sellers and the fiesta. The plan and its sizes are in [OLD_SQUARES.md](../city_kit/OLD_SQUARES.md). Everything is drawn by code: no photo is part of a texture, and no piece copies one real building.

```bash
python tools/square_kit/make.py target/square_kit
```

```bash
python tools/square_kit/picture.py target/square_kit target/square_pictures plaza
```

`make.py` needs numpy, scipy, pillow and the font DejaVu Sans Bold, and takes names of pieces after the folder. `picture.py` needs bpy and the other kits in `target/`. Its scenes are `plaza`, `town-hall-side`, `fiesta`, `san-pedro` and `iglesia-vieja`.

| File | What is in it |
|---|---|
| `old.py` | Walls with deep openings, sagging roofs, doors, windows, bells, fruit, and the plaster that falls off mud brick |
| `churches.py`, `square.py`, `row.py`, `sellers.py` | The pieces |
| `town.py` | The plan of the square of Vieja Las Flores and its blocks, which [`tools/plaza`](../plaza/README.md) puts on the map |
| `make.py`, `picture.py` | Write the files, draw them |

## How the pieces join

Metres, y up in the files. The front looks to +z in the file, which is -y in the code. The ground is at 0, and a house is 0.3 m deeper than that.

- **Square**: `square-path` tiles of 3 x 3 m, 0.15 m above the street. `square-centre` is 12 m wide, and `bandstand` stands in it with its two stairs at the openings. Beds are 6 x 6 m. `tree-bed` is empty: put a tree of the plant kit in it, 0.4 m up.
- **Streets**: `cobble-street` and `broken-street` are 6 x 6 m and run along the front axis.
- **Fronts**, side by side with no gap: `mud-house`, `arcade-stone`, `arcade-timber`, `broken-house` and `brick-block` are 6 m wide, `balcony-house` and `three-shops-house` 9 m, `town-hall` 21 m, `town-hall-new` 15 m, `old-theatre` 12 m and its gable 13 m. `corner-shop` is 9 x 9 m with its door on the corner at the front left.
- **Churches**: `atrium-wall` every 6 m and `atrium-gate`, 3.6 m wide, go round a churchyard. `church-steps` climb 1.2 m: lift the church by as much.
- **Old bridge**, along x with its road at 0: put `old-bridge` every 12 m. Its foot is at -8.
- **Cables**: `cable-knot` reaches 9 m to four sides.
- **Vehicles** have their nose at the front. They and the small wheel do not move.
- **Night**: lamps, candles, coals, bulbs and the burning wheel of the fireworks shine by themselves. Add a light of your own where they must light a wall.

Most pieces have one or two versions for a distance, `-lod1` and `-lod2`.
