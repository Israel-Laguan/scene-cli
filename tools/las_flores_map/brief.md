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
- `scenes`: places where we have or want 3D scenes. We have one: `target/usd_city_stage`, 186 x 186 m, with its north-west corner at the scene origin, axes as here, Mercado Central at scene (66, 0, 93) and a hill with houses north of it. Put its origin so that it lies on Avenida de las Naciones, and orient nothing: north is north in both. Suggest about eight more, one for each kind of ground and district, each with a place, a size in metres and one sentence on why.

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
