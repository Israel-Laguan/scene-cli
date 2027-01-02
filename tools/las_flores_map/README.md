# The map of Las Flores

A made-up map of Las Flores Free City, 72 x 52 km, that 3D scenes are built from. The [brief](brief.md) says what it must be: Andes in the north, forest in the west, desert in the east, ocean in the south, and the airport and the port on the central axis. The coast runs from the north-west to the south-east. The new city lies west of the axis, and Vieja Las Flores lies 34 km east of the centre. On the way one passes empty land, the airport and the port, plains with livestock, suburbs and a large industrial centre.

![The map](map.png)

## Axes

Metres. x grows to the east, y is up and z grows to the south, as in our USD scenes. x = 0 is the central axis and z = 0 is the coast at the port, so land has a negative z. The frame goes from x -34000 to 38000 and from z -36000 to 16000. North is north in every scene.

## Files

| File | What it is |
| --- | --- |
| `plan.py` | Everything typed by hand: coast, rivers, districts, places, ranches, roads, lines, crops, livestock, scenes |
| `build.py` | Makes the files below. About 80 seconds, with the same bytes each time |
| `draw.py` | Draws `map.png` again from the other files |
| `map.json` | Every feature with its numbers. This is the map |
| `height.png` | The ground, 16 bits, 20 m for a pixel. Height = -100 + grey x 0.1 m |
| `scenes/ID.png` | Finer ground of each scene and 200 m around it, 16 bits, 5 m for a pixel. Place and scale are in `terrain` of the scene |
| `ground.png` | The kind of ground for each pixel, as an index into `ground.kinds` of `map.json` |
| `map.png` | The picture |
| `check.py` | Checks the brief. Ends with an error if a line fails |
| `site.py` | Tells a scene builder what is at a place, from the finer ground where there is some |

Heights of rivers and lakes are beds. The level of the water is in `map.json`: `water` for each point of a river, `level` for a lake. The dams are lines with a crest, not part of the ground. `stones` is the width of the pale river bed around the water.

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
3. Run `build.py`, then `check.py`. The check counts 87 places, so change that number too.
4. Look at `map.png`. `build.py` prints the names that found no room. A name can get a place by hand in `SHIFT` of `draw.py`.

A ranch, farm or hamlet goes into `FARMS` instead. It gets `invented: true`.

For a scene, add a line to `SCENES` with its north-west corner and its size.

## The way to Vieja Las Flores

`drives` in `map.json` has the drive from the Plaza de la Constitución to the terminal: for every 500 m the part, position, height, ground, what lies left and right at 120 m, places within 700 m, the distance to the viaduct, and the time. `parts` of the drive sums them up:

| Part | `part` | Kilometres | What one sees |
| --- | --- | --- | --- |
| 1 | `ciudad` | 2.9 | The new city. Its three suburbs lie around it, behind a belt of green |
| 2 | `tierra_vacia` | 8.0 | Scrub and sand, with only the road, the viaduct and the railway |
| 3 | `puerto_y_aeropuerto` | 6.0 | Open ground. The airport is to the north and the port to the south |
| 4 | `llanos` | 12.7 | Dry grass, fences, herds, tanks, corrals and ranches. Crops only along the river |
| 5 | `afueras` | 3.0 | Single houses, then hamlets, then streets |
| 6 | `industria` | 3.9 | The Zona Industrial, north of the road |
| 7 | `vieja_las_flores` | 1.3 | The old town, up to the terminal |

- 37.9 km and 41 minutes by car: Avenida Independencia to the axis, then Carretera del Valle. 17 km are at 40 km/h, in all parts but 2 and 4, and the rest at 80 km/h.
- 39.1 km and 32 minutes on Línea 1, with 8 stops. Trains go 60 km/h in town and 110 km/h between x = -8650 and 15000, and a stop takes half a minute. We chose these numbers.
- The three metro lines share one viaduct in the empty land. Línea 3 leaves it for the port, and Línea 2 goes on to the factories.
- The Autopista de Circunvalación Exterior ends north of Vieja Las Flores, on Carretera del Río, and does not cross the river.

`sectors` has the parts of a district with a border of their own: Vieja Las Flores, the small industrial zone at the port, the plains and the outskirts. `green_belts` are the strips between the centre and its suburbs.

On the plains, `pastures` has the blocks with their animals. Only the ground `pasture` in a block belongs to it. `fences`, `herds`, `water_tanks` and `corrals` lie in them, and `houses` are the single houses where the outskirts begin. Along the river, `fields` has the blocks with their crop, `canals` the canals, and `tree_rows` the rows of cane, eucalyptus and molle. `streets` has the streets of houses. `zones` tells which ground and plants belong to which height. The looks of the valley, the desert and the slopes follow a reference of the country around Tacna.

## The scene that exists

`target/usd_city_stage` stands in Vieja Las Flores, at the last stop of Línea 1. Its corner is at map (22507, -7510) and its ground at 33 m, more than 4 m above the river. Scene (sx, sy, sz) is map (sx + 22507, sy + 33, sz - 7510).

- Its avenue, at sx = 93, is the Avenida de la Terminal at x = 22600. The lore has no name for it, so this one is made up.
- The street at sz = 147 is the Carretera del Valle, which goes on to Puente Viejo. The others are Calle Primera to Cuarta and Pasaje Primero to Cuarto, names made up too.
- The track of Línea 1 ends 40 m north of the scene. The hill behind it is the Loma Vieja.
- Its market is a street market at (22573, -7417), not Mercado Central.

To move it, change `OLD_SCENE`, `OLD_HILL`, `TERMINAL`, the point of the station and the line in `SCENES` of `plan.py` together. `check.py` fails if one of them stays behind.

`kit` in `scenes` is `vieja` for the worn street kit and `nueva` for the kit of the [new city](../city_kit/NEW_CITY.md). Scenes in nature have none.

## The main square

`plaza_mayor` is the square of Vieja Las Flores, between the terminal and the river, and [`tools/plaza`](../plaza/README.md) builds it. Calle Tercera comes from the station and ends at it. `PLAZA` in `plan.py` has its middle and its level ground. The lore speaks of plazas in the old town but names none, so this name and the names of its streets are made up: Calle de la Iglesia, Calle de los Portales, Calle del Bazar, Calle del Cabildo and Malecón Viejo.

## Names that point the wrong way now

The map turns the lore a quarter to the left and keeps the names.

| Name | Where it lies now |
| --- | --- |
| North District, North Las Flores, Terminal Norte of Línea 1 | West |
| Northeast District | North-west |
| South District, South Las Flores, Community Center South | East |
| Southeast District (airport) | North, on the axis |
| Far South District | Far east |
| Van der Meer Northern Mine, Southern Mine | West of the river in the mountains, and east of Vieja Las Flores |

## Distances

Lore is `lore/geography.md`, map is a straight line, both in km. The last column is the time by car in the lore. The centre is the World Trade Center, and the piers are the end of the Muelle Central.

| From - to | Lore | Map | Difference | Lore, minutes |
| --- | --- | --- | --- | --- |
| Las Tres Montañas - Central Business District | 10 | 37.2 | +27.2 | 15 |
| Las Tres Montañas - Old Las Flores | 12 | 22.7 | +10.7 | 20 |
| Embajada de China - Central Business District | 3 | 3.9 | +0.9 | 5 |
| Bahía de las Olas - Old Las Flores | 8 | 38.2 | +30.2 | 15 |
| Aeropuerto Internacional - Central Business District | 6 | 11.7 | +5.7 | 10 |
| Colegio Chino-Latino - Central Business District | 2 | 5.4 | +3.4 | 5 |
| Bahía de las Olas - Central Business District | 3 | 4.6 | +1.6 | 5 |
| Port piers - Central Business District | 2 | 15.0 | +13.0 | 5 |
| Port piers - Old Las Flores | 5 | 24.5 | +19.5 | 10 |
| Aeropuerto Internacional - Old Las Flores | 8 | 23.2 | +15.2 | 15 |
| San Pedro de los Pescadores - Old Las Flores | 15 | 8.8 | -6.2 | 25 |
| San Pedro de los Pescadores - Central Business District | 12 | 42.7 | +30.7 | 20 |
| Old Las Flores - Central Business District | 4 | 34.3 | +30.3 | 8 |
| Represa Río Grande - Central Business District | 8 | 39.8 | +31.8 | 15 |
| Represa Río Grande - Old Las Flores | 10 | 22.0 | +12.0 | 20 |
| Represa Río Grande - Port piers | 8 | 38.1 | +30.1 | 15 |
| Represa San Miguel - Old Las Flores | 5 | 1.7 | -3.3 | 10 |
| Represa San Miguel - Central Business District | 8 | 35.9 | +27.9 | 15 |
| Represa San Miguel - Port piers | 10 | 25.9 | +15.9 | 20 |
| Mina Norte Van der Meer - Old Las Flores | 9 | 21.9 | +12.9 | 15 |
| Mina Norte Van der Meer - Central Business District | 7 | 38.0 | +31.0 | 12 |
| Mina Norte Van der Meer - Port piers | 8 | 36.8 | +28.8 | 15 |
| Mina Sur Van der Meer - Old Las Flores | 3 | 1.9 | -1.1 | 8 |
| Mina Sur Van der Meer - Central Business District | 6 | 35.6 | +29.6 | 10 |
| Mina Sur Van der Meer - Port piers | 7 | 25.2 | +18.2 | 12 |

The brief puts Vieja Las Flores 30 to 36 km from the centre, and that makes most of the difference. The lore says 4 km and 8 minutes, and the map has 34 km and 41 minutes. The table of the lore has no row for a place in the Zona Industrial. The dams and the mines lie behind Vieja Las Flores, so they are as far away. The mountains are 36 km from the coast at the axis.

## Where the lore cannot be true here

| Lore | Map | Why |
| --- | --- | --- |
| The areas of the 11 rows of the table give 160 km², the total says 150 | Old Las Flores (11.6 km²) is a part of the South District (188 km²) | The brief gives the South District the whole valley, without a limit |
| No area for the Southeast District | 31 km² | Chosen: the open land around the airport |
| Zona Industrial lies between the city and Old Las Flores, and the Electra factory is near the port | At Vieja Las Flores, 17.4 km². Electra is 21 km from the port and 31 km from the centre, Zona Franca 22 km from the port | The brief. Before, they were 7, 8 and 2 km. Only 3.3 km² of industry stay at the port |
| The Circunvalación de Las Flores gives access to the industrial zones | It only goes around the centre | The same |
| Isla de Oro is 8 km², and its district 10 km² | 1.8 km², and the district 12.3 km² with it | Both cannot be. The area of the district is a check |
| Los Andes District is 1500 to 3000 m high | Its places are at 1060 to 1740 m | Dam, mines and vineyard are "in the foothills". The range behind has the heights |
| The Northeast District is 10 to 30 m high | 30 to 75 m at its places | The brief wants houses on foothills just north of the city |
| The Andes mine is 5 km from the river, the valley mine 3 km, the southern mine 1 km | 4.7, 1.6 and 1.0 km (from the east branch) | The Los Andes District has only 5 km² |
| San Pedro is on the Río de las Flores, downstream of Old Las Flores | On an east branch of the river, upstream, 8.8 km from Vieja Las Flores | The river ends in the delta at the port, and the desert is in the east |
| The river flows along the eastern edge of the valley | It flows through the middle | The brief |
| Línea 1 ends in North and Old Las Flores | It follows the avenue north to south, and its two ends turn west and east. The east end is 24 km longer than the city | Streets were not turned, districts were |
| Línea 2 has 23 stations, its west end is at the port, and a part of it is a tunnel | 9 stations, those with a name or a clear place. It starts in the centre and passes 2 km north of the port. The data has no tunnel | The rest have no names, and the factories are in the east now |
| Línea 3 has its page in the Port District | It goes on from Universidad Nacional to the port, on the viaduct of Línea 1 for a part | So that it touches its district |
| The Parque de Atracciones and the Acuario are in the City District in one page and in the Port in another | Port, next to the delta | The folder, and the Acuario looks over the delta |
| The Mirador de la Costa, a cliff over the sea, is next to Sierra Verde Park | Not on the map | The park is 4.5 km inland, near the airport |
| Avenida Independencia goes to Old Las Flores on the last map | It ends at the axis, and Carretera del Valle goes on | The way is 34 km long now, and the avenue belongs to the city |
| No forest in the real country that the looks come from | Forest in the west | The brief |
| El Barrio de los Chinos is next to the financial centre | 2.0 km east of it, on Bulevar Progreso | It is a place of the Central District, which is a ring around the city |

## Limits

- Streets of houses are straight lines made by a program where the ground is urban, in the two directions of the avenues of their district. Only those around the scene of Vieja Las Flores were planned by hand.
- Mountain roads go up to 15%.
- The metro lines have the height of the ground. The data does not say how high or deep the track is.
- Ground is 20 m for a pixel, and 5 m in the patches. Small dunes, field banks and terraces are not in it.
