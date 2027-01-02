# Brief: the map of Las Flores Free City

From Israel, 1 January 2027. Ranked: first "Fixed", then "Turned lore", then distances and areas of the lore.

Folder for the output: `tools/las_flores_map`. Python: `target/venv/bin/python` (it has numpy, scipy, Pillow and usd-core). Lore, to read only: `/home/user/Israel-Laguan/las_flores_city/content` (`lore/geography.md`, `lore/city_overview.md`, `lore/city_map_layout.md`, `lore/transportation.md`, `lore/climate.md` and `districts/*`).

## Fixed

- Andes in the north, forest in the west, desert in the east, ocean in the south.
- The Río de las Flores comes from the Andes and ends in the ocean.
- The city (New Las Flores, with its centre) lies in the western half. Old Las Flores lies in the eastern half. They are separate centres with other districts between them.
- The airport and the port lie on the central axis, the north-south line x = 0. The port is where the axis meets the ocean. The airport is inland.

## Turned lore

The written lore has the Andes in the east, the ocean in the west, the desert in the south and swamps in the north. This map turns it a quarter turn to the left, so a direction in the lore changes like this:

| Lore says | On this map |
| --- | --- |
| East | North |
| North | West |
| West | South |
| South | East |

Turn directions between districts and places in the same way. Keep the names, even if "North District" now lies in the west, and list those names in the README, because Israel may want new ones. Streets are an exception: Avenida de las Naciones still runs north-south and Avenida Independencia east-west, as `city_map_layout.md` says, and the metro (Línea 1, red) follows Avenida de las Naciones.

The river goes through the Agricultural Valley, Old Las Flores and the port area, then ends in a delta. So it passes east of the city. Choose how it gets to the delta near the port without cutting the runway or the city centre.

## Size and axes

- Metres. x grows to the east, z grows to the south, y is up. These are the axes of our USD scenes. x = 0 is the central axis, and z = 0 is the coast at the port, so land has a negative z.
- The land from the coast to the high Andes is about 20 km. Frame: x from -12000 to 12000, z from -22000 to 4000. The lore has 150 km² of districts. Ground outside them is land of the free city or nature.
- Heights follow `geography.md`: coast 0 to 5 m, centre 10 to 30 m, desert 100 to 200 m, forest and swamps 5 to 15 m near the city, Andes 1500 to 3000 m at the north edge. Foothills with houses on them start just north of the city. The sea floor goes down to about -60 m at the south edge.

## What must be on it

- All districts of `content/districts` that are areas (river and forest are nature, not districts), as polygons with their area and the area in the lore.
- All places in `content/districts/*/locations`, each as a point with `id` (the folder name), name, district, position, height, kind (landmark, neighbourhood, transport, nature, industry, commerce, culture, government, education, leisure), and the direction that its front looks. Lines such as avenues and metro lines are lines, and also have a point for the label.
- River with its tributary or dam lakes, delta, coast with the bay and beaches, port piers, runway.
- Roads: the arteries of `city_overview.md` and `city_map_layout.md`, the Circunvalación as a closed ring around the centre, and roads to the outer places. The three metro lines with their stations.
- Ground types as a raster or polygons: ocean, beach, river, swamp, forest, farmland, scrub, desert, rock, snow, urban.
- `scenes`: places where we have or want 3D scenes. We have one: `target/usd_city_stage`, 186 x 186 m, with its north-west corner at the scene origin, axes as here, a market at scene (66, 0, 93) and a hill with houses north of it. Orient nothing: north is north in both. Its place has changed, see "Change 1". Suggest about eight more, one for each kind of ground and district, each with a place, a size in metres and one sentence on why.

## Checks

- Every line of "Fixed", with a margin: the city centre at least 1 km west of the axis and Old Las Flores at least 1 km east of it. Airport and port at most 250 m from the axis.
- River: always downhill, from above 1500 m to the sea, and it passes within 500 m of Old Las Flores and through the port or delta area.
- Places inside their districts, on land (except what floats or is sea), and no two closer than 150 m unless the lore says so.
- Districts closed, without overlap, and each within 25% of its area in the lore.
- The distances of `geography.md` as a table in the README: lore, map, difference. These do not fail, but the brief above explains most of the difference.
- Roads cross the river only at bridges that are in the data, and the grade of an artery stays below 12%.
- Runway straight, at least 2500 m, on ground that varies less than 5 m, with no district of houses within 1 km of either end in its direction.

## The picture

A clear, good-looking map at about 2400 px on the short side: soft relief shading from the north-west, the colours of each ground type, districts as light outlines, and a few styles of text. Names in Spanish as in the lore, title "Las Flores Ciudad Libre, 2077". All names must be readable: number the places in the centre and list them in a legend or an inset if they are too dense.

## Change 1: the scene that exists moves to Vieja Las Flores

From Israel, 1 January 2027. The worn street kit belongs to Vieja Las Flores, and the centre gets a second, futuristic kit (`tools/city_kit/NEW_CITY.md`). The train is the same in both.

- The scene of `target/usd_city_stage` now stands in Vieja Las Flores, at Terminal Vieja Las Flores, the last stop of Línea 1. Its id becomes `terminal_vieja_las_flores`. Its market is the street market of the old town, not Mercado Central.
- What the scene needs around it: the metro comes over an avenue that runs north-south at scene x = 93, and the station lies from scene z = 87 to z = 135. The track of the scene goes on for about 40 m past both its edges. A first hill with houses begins about 20 m north of the scene and rises to about 45 m above it within 150 m. Roads leave at scene z = 3, 39, 75, 147 and 183 to the east and west, and at x = 3, 45, 141 and 183 to the north and south. The ground of the scene is flat.
- Keep Vieja Las Flores near the river, above the flood, and Puente Viejo as its own suggested scene without overlap.
- Mercado Central stays where it is, as a suggested scene for the second kit: a market with a front of glass and steel. Its avenue and Línea 1 no longer need a hill or a tunnel there, so take those away unless something else needs them.
- In `scenes`, add `kit`: `vieja` or `nueva` for scenes in town, and nothing for nature.

## Change 2: a broader land, a diagonal coast, and a long way to Vieja Las Flores

From Israel, 1 January 2027: the map becomes broader, the coast more diagonal, and the way from the city to Vieja Las Flores long, through farms that go on and on for someone in a car. Where this differs from the text above, this wins. "Fixed" still holds: Andes north, forest west, desert east, ocean south, airport and port on the axis x = 0.

**Size.** Frame: x from -34000 to 38000, z from -36000 to 16000. The axes, the metres and z = 0 at the port stay. The Andes still reach 1500 to 3000 m, now with a wider band of foothills.

**Coast.** It runs from the north-west to the south-east, about 20 to 30 degrees off east-west over the whole width, with bays and headlands so that it is not a ruled line. It passes the port at (0, 0). So the sea is south and south-west, the west coast lies further north, and the east coast further south.

**Distance.** From the centre of the city (Plaza de la Constitución) to Terminal Vieja Las Flores:
- 30 to 36 km in a straight line, with the centre about 11 to 15 km west of the axis and Vieja Las Flores about 18 to 23 km east of it.
- 40 to 60 minutes by car on the main road. Use 40 km/h in town, 80 km/h on the open main road, 100 km/h on motorways, and compute it along the line in the data.
- 25 to 40 minutes on Línea 1, with few stops in the open country. It runs on its viaduct over the fields, in sight of the road for most of the way.

**The farms.** Between the last houses of the city side and the first of Vieja Las Flores, the main road crosses at least 15 km of farmland in one piece, and fields reach at least 1.5 km to each side for most of that. The Río de las Flores runs through this valley: it leaves the Andes in the east, passes Vieja Las Flores, turns west-south-west through the fields, and reaches the sea in the delta just east of the port. Fields go right up to the houses of Vieja Las Flores on every side except the river and the desert. Beyond it, farms get thinner and the desert begins.
- Show it as different fields: blocks along irrigation canals, lines of trees, a few hamlets, farms (haciendas) and a road stop, each as a place with `kind` and `invented: true`. About 8 to 12 of them, with plain Spanish names.
- The drive in the data: `drives`, with one entry from the centre to Vieja Las Flores that gives for every 500 m the position, height, ground, what is next to the road, and the time.

**Districts.** City, Central, Port, Industrial and the others keep the areas of the lore. They stay together around the centre and the axis, so that the city reads as one. Distrito Sur now holds the whole valley with Vieja Las Flores and has no limit of area. Leave open country between it and the city districts where you can.

**Scenes.** The scene that exists keeps everything "Change 1" asks for, at the new place. Keep the others, and add two along the drive: one of fields with the road and the viaduct of Línea 1, and one of a hamlet or road stop.

**Terrain files.** A coarser `height.png` is fine, 20 m per pixel, but write a finer patch, 5 m or less, for each scene (`scenes/ID.png`, 16-bit, with its place and scale in `map.json`), and let `site.py` use it. Every file below 8 MB.

**Checks.** All of the above, in `check.py`. Turn off only what this change makes wrong, and list those lines in the report. The table of distances with the lore stays, and gets a column for what the lore gives in minutes.

**Picture.** Landscape, at least 4800 px wide, with the whole land in one view and two insets: the centre, and Vieja Las Flores with its terminal. Show the fields as fields, not as one flat green.

## Change 3: what one sees on the way, in this order

From Israel, 2 January 2027. Where this differs from the text above, this wins. Size, coast, Andes, forest, desert, the axis and the distance to Vieja Las Flores stay as they are.

Along the main road and the train from west to east:

1. **The new city** (Distrito Ciudad and Central) with **three suburbs around it**: Distrito Norte, Distrito Noreste and Costa Pacífica. Each reads as a suburb of its own, with a little green between it and the centre.
2. **Empty land**: at least 5 km with only the main road and the train. No district grid, no factories, no houses, no fields. Dry scrub and sand.
3. **The airport and the port** on the axis, with the road between them. The land around that road is not industrial: open ground, with the few places of the lore that belong to the airport or the port. **One small industrial zone right by the port**, at most 4 km².
4. **Plains with livestock**: at least 10 km in one piece along the road. Large pastures, dry grass, fences, corrals, water tanks, some ranches, few trees. They replace the crops there. Crops stay on the irrigated strip along the river and around Vieja Las Flores.
5. **Suburbs of Vieja Las Flores**, which begin slowly: single houses, then hamlets, then streets, over about 3 km.
6. **A large industrial centre at Vieja Las Flores**, with the factories and areas of the Zona Industrial of the lore (Electra and the others). It stands between the suburbs and the old town or beside it, north of the road if that fits, not inside the scene that exists.

**Autopista de Circunvalación Exterior**: it does not cross the Río de las Flores. It ends on the north side of Vieja Las Flores, west of the river, where it meets a street into the town. San Pedro and the east are reached by the roads that start in Vieja Las Flores.

Rename or move invented farms so that they fit: ranches (estancias) on the plains. The scenes `campos` and `parador` move with the change, the first one to the plains with livestock, and the scene of the factories moves with the factories. `drives` shows the six parts in order, as `part` for every step.

**Checks**: the order and the lengths of the six parts, the area of the zone at the port, no industry near the road from airport to port except that zone, and the end of the Circunvalación.

One sentence of Israel's message was cut off ("the city should"). More about the city may come later.
