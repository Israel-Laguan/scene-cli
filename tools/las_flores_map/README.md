# The map of Las Flores

A made-up map of Las Flores Free City, 24 x 26 km, that 3D scenes are built from. The [brief](brief.md) says what it must be: Andes in the north, forest in the west, desert in the east, ocean in the south, and the airport and the port on the central axis.

![The map](map.png)

## Axes

Metres. x grows to the east, y is up and z grows to the south, as in our USD scenes. x = 0 is the central axis and z = 0 is the coast at the port, so land has a negative z. The frame goes from x -12000 to 12000 and from z -22000 to 4000. North is north in every scene.

## Files

| File | What it is |
| --- | --- |
| `plan.py` | Everything typed by hand: coast, rivers, districts, places, roads, lines, scenes |
| `build.py` | Makes the four files below. About 70 seconds, with the same bytes each time |
| `draw.py` | Draws `map.png` again from the other three |
| `map.json` | Every feature with its numbers. This is the map |
| `height.png` | The ground, 16 bits, 10 m for a pixel. Height = -100 + grey x 0.05 m |
| `ground.png` | The kind of ground for each pixel, as an index into `ground.kinds` of `map.json` |
| `map.png` | The picture |
| `check.py` | Checks the brief. Ends with an error if a line fails |
| `site.py` | Tells a scene builder what is at a place |

Heights of rivers and lakes are beds. The level of the water is in `map.json`: `water` for each point of a river, `level` for a lake. The dams are lines with a crest, not part of the ground.

## Use it

From the repository root:

```bash
target/venv/bin/python tools/las_flores_map/build.py
```

```bash
target/venv/bin/python tools/las_flores_map/check.py
```

```bash
target/venv/bin/python tools/las_flores_map/site.py bahia --out target/bahia.json
```

`site.py` takes the id of a place, the id of a scene, or a point as `x,z`. With `--out` it writes the terrain around it as a grid of heights. In sight means that no hill is in the way. It knows nothing of houses or trees.

The picture needs the fonts Inter, DejaVu Serif and Liberation Serif in `/usr/share/fonts`. Other versions of them or of Pillow can give other bytes.

## Add a place

1. Add a line to `PLACES` in `plan.py`, under its district: id, x, z, kind, the way its front looks, and the Spanish name.
2. If its name in the lore is another one, add that to `LORE_NAMES`.
3. Run `build.py`, then `check.py`. The check counts 75 places, so change that number too.
4. Look at `map.png`. `build.py` prints the names that found no room. A name can get a place by hand in `SHIFT` of `draw.py`.

For a scene, add a line to `SCENES` with its north-west corner and its size.

## The scene that exists

`target/usd_city_stage` has its corner at map (-2493, -1640). Scene (sx, sy, sz) is map (sx - 2493, sy + 11, sz - 1640). Mercado Central is then at (-2427, -1547), and the avenue of the scene, at sx = 93, is Avenida de las Naciones at x = -2400. The hill of houses is the Cerro del Mercado. The avenue, which ends at the hill in the scene, goes on through a tunnel of 415 m on the map.

## Names that point the wrong way now

The map turns the lore a quarter to the left and keeps the names.

| Name | Where it lies now |
| --- | --- |
| North District, North Las Flores, Terminal Norte of Línea 1 | West |
| Northeast District | North-west |
| South District, South Las Flores, Community Center South | East |
| Southeast District (airport) | North, on the axis |
| Far South District | Far east |
| Van der Meer Northern Mine, Southern Mine | West of the river in the mountains, and east of Old Las Flores |

## Distances

Lore is `lore/geography.md`, map is a straight line, both in km. The centre is the World Trade Center, and the piers are the end of the Muelle Central.

| From - to | Lore | Map | Difference |
| --- | --- | --- | --- |
| Las Tres Montañas - Central Business District | 10 | 12.8 | +2.8 |
| Las Tres Montañas - Old Las Flores | 12 | 13.0 | +1.0 |
| Embajada de China - Central Business District | 3 | 3.6 | +0.6 |
| Bahía de las Olas - Old Las Flores | 8 | 11.9 | +3.9 |
| Aeropuerto Internacional - Central Business District | 6 | 5.9 | -0.1 |
| Colegio Chino-Latino - Central Business District | 2 | 4.7 | +2.7 |
| Bahía de las Olas - Central Business District | 3 | 5.6 | +2.6 |
| Port piers - Central Business District | 2 | 6.3 | +4.3 |
| Port piers - Old Las Flores | 5 | 7.0 | +2.0 |
| Aeropuerto Internacional - Old Las Flores | 8 | 6.4 | -1.6 |
| San Pedro de los Pescadores - Old Las Flores | 15 | 9.0 | -6.0 |
| San Pedro de los Pescadores - Central Business District | 12 | 15.0 | +3.0 |
| Old Las Flores - Central Business District | 4 | 7.3 | +3.3 |
| Represa Río Grande - Central Business District | 8 | 13.7 | +5.7 |
| Represa Río Grande - Old Las Flores | 10 | 11.9 | +1.9 |
| Represa Río Grande - Port piers | 8 | 17.9 | +9.9 |
| Represa San Miguel - Old Las Flores | 5 | 1.7 | -3.3 |
| Represa San Miguel - Central Business District | 8 | 8.9 | +0.9 |
| Represa San Miguel - Port piers | 10 | 7.8 | -2.2 |
| Mina Norte Van der Meer - Old Las Flores | 9 | 12.0 | +3.0 |
| Mina Norte Van der Meer - Central Business District | 7 | 12.7 | +5.7 |
| Mina Norte Van der Meer - Port piers | 8 | 17.4 | +9.4 |
| Mina Sur Van der Meer - Old Las Flores | 3 | 1.9 | -1.1 |
| Mina Sur Van der Meer - Central Business District | 6 | 8.6 | +2.6 |
| Mina Sur Van der Meer - Port piers | 7 | 6.7 | -0.3 |

Three rules of the brief make most of the difference. The mountains are 20 km from the coast, so a dam cannot be 8 km from the port. The two centres lie on two sides of the axis, with 19 km² of Zona Industrial between them. And the port is on the axis, while the centre is in the middle of its own 30 km².

## Where the lore cannot be true here

| Lore | Map | Why |
| --- | --- | --- |
| The areas of the 11 rows of the table give 160 km², the total says 150 | Old Las Flores (9.4 km²) is a part of the South District (17.8 km²) | Without the row of Old Las Flores both areas and people add up |
| No area for the Southeast District | 16.8 km² | Chosen. So all districts are 176 km² |
| Isla de Oro is 8 km², and its district 10 km² | 1.8 km², and the district 12.3 km² with it | Both cannot be. The area of the district is a check |
| Los Andes District is 1500 to 3000 m high | Its places are at 1110 to 1740 m | Dam, mines and vineyard are "in the foothills". The range behind has the heights |
| The Northeast District is 10 to 30 m high | 30 to 90 m | The brief wants houses on foothills just north of the city |
| The Andes mine is 5 km from the river, the valley mine 3 km, the southern mine 1 km | 4.6, 1.6 and 1.0 km (from the east branch) | The Los Andes District has only 5 km² |
| San Pedro is on the Río de las Flores, downstream of Old Las Flores | On an east branch of the river, upstream | The river ends in the delta at the port, and the desert is in the east |
| The river flows along the eastern edge of the valley | It flows through the middle | The brief |
| Línea 1 ends in North and Old Las Flores | It follows the avenue north to south, and its two ends turn west and east | Streets were not turned, districts were |
| Línea 2 has 23 stations | 9, those with a name or a clear place | The rest have no names |
| Línea 3 has its page in the Port District | It goes on from Universidad Nacional to the port | So that it touches its district |
| The Parque de Atracciones and the Acuario are in the City District in one page and in the Port in another | Port, next to the delta | The folder, and the Acuario looks over the delta |
| The Mirador de la Costa, a cliff over the sea, is next to Sierra Verde Park | Not on the map | The park is 9 km inland |
| El Barrio de los Chinos is next to the financial centre | 2.7 km east of it, on Bulevar Progreso | It is a place of the Central District, which is a ring around the city |

## Limits

- Streets of houses are not on the map, only the roads with a name and those that reach a place.
- Mountain roads go up to 15%. Their bends are found by a program, and some are tight.
- The metro lines have the height of the ground. The data does not say how high or deep the track is.
- Ground is 10 m for a pixel. A scene needs its own finer ground near the camera.
