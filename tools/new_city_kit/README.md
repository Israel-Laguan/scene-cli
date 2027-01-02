# The kit of New Las Flores

Public works of the new city, from [the plan](../city_kit/NEW_CITY.md). All four steps are made: cable car, bus line and street pieces, the towers and the plaza of the Financial District, the market, public buildings and homes, and the bridges, river, airport, port and energy. That is 91 pieces.

    python tools/new_city_kit/make.py target/new_city_kit [NAME...]
    python tools/new_city_kit/draw.py target/new_city_kit target/new_city_pictures [avenue roofs station plaza plaza-night market-inside barrio under-metro valley-river bay desert NAME...]

The first needs numpy, scipy, pillow and the font DejaVu Sans Bold. The second needs Blender's `bpy`, and for its scenes the old kit in `target/city_kit_final` and the plants in `target/plant_kit`. The toolbox is that of [the mining kit](../mine_kit/README.md).

Units are metres, y is up and the front looks to +z. Everything stands on the 3 m grid of the old kit and has its curb of 0.15 m.

How pieces join:

- **Cable car**, along x: `cable-station-hall`, then `cable-station-end` 16.5 m further on +x, then a `cable-tower` about every 150 m with a `cable-span` between two. Cables are 6.4 m apart. They hang at 10.5 m in the station and at 24.6 m on a tower. The origin of `cable-cabin` is on the cable. The span has no piece from the station up to the first tower: use a thin cylinder.
- **Bus line**, along x: `bus-lane` is 12 x 3 m. `bus-station` is 6 m long in a strip of 6 m, ten make a station of 60 m, and `bus-station-ramp` is the entrance at -x. `metro-bus` has its doors on the left.
- **Street**: `cycle-track` takes the place of a strip of sidewalk. `bike-rack`, `bus-shelter`, `kiosk`, `street-bollards` and `car-charger` stand on the sidewalk. `shade-canopy` is a hexagon with sides of 14.5 m, so the next one stands 25.1 m away.

- **Towers**: walls are 3 m wide with their origin at the bottom middle of the wall line, as in the old kit, and corners are quarter circles in a tile of 3 x 3 m. A floor is 4 m high. `tower-lobby`, `tower-boutique`, `tower-entrance` (two modules wide) and `sky-garden` are 8 m. The white wave meets at every joint. `high_rise` in `draw.py` shows how to stack them. Mix `tower-wall-lit` among the others, about one in six.
- **Walkway**, along x: `raised-walkway` is 6 m long with its floor at 8 m, and `walkway-leg` stands below it every 12 or 18 m.
- **Plaza**: `kinetic-floor`, `pale-sidewalk` and `water-channel` are tiles of 3 x 3 m with their top at the curb, 0.15 m. Put `glow-tree`, `sensor-pole` and `light-banner` on top.

- **Mercado Central**, along x: `market-hall` is a bay of 6 m, 18 m deep. `market-front` and, once in the middle, `market-front-sign` stand 9.2 m in front of its middle line, and `market-gable` closes the -x end. `fruit-stall` and `market-kitchen` stand on its floor.
- **Flats**: modules of 3 m and floors of 3 m, as in the old kit, so its roofs and tanks fit. `flat-ground` is 6 m wide.
- **Homes that grow**: `half-house` is 6 x 6 m with its right half empty. Put one of `infill-brick`, `infill-timber` or `infill-yard` at the same place, or none.
- **Public buildings** and `show-front` are whole buildings with the street at -y. `school-bay` repeats every 6 m.
- **Large bridge**, along x with its road at z = 0: put `bridge-deck` every 12 m, `bridge-pylon` once for 120 m of deck (its foot is 26 m below the road), and `bridge-pier` where there are no stays. `ramp-curve` is a quarter turn with a middle radius of 24 m.
- **Footbridge**: `footbridge-spiral` climbs 5.5 m, and `footbridge-span` is 24 m long with its floor at z = 0.
- **Hill**: `hill-escalator` climbs 6 m in 15 m along x, and the next pair starts where it ends. `hill-lift` reaches the upper street at 15 m.
- **River**, along x: `river-channel` and `river-channel-ramp` are 12 m long and 30 m wide, with the street at z = 0 and the bed 5 m below.
- **Seafront**, along x: `seafront` is 12 m long with the sea at -y, 2.6 m below. Put `sea-mast` and palms on it.
- **Airport and bus terminal**: bays of 12 m and 6 m along x. `quay-crane` has its rails 16 m apart and the ship at -y.
- **Energy**: rows of `solar-row` 7.5 m apart. Turn each `heliostat` by half of the way between the sun and `solar-tower`. Its receiver is very bright on purpose.
- **`street-camp`** fits between two columns of the metro.

Pieces with light carry it in the file: `KHR_materials_emissive_strength`, and for the tree and the banner a picture of what shines. In a dark scene nothing else is needed. Glass that one can look through (`clear`) is a blended material: sort it last.

Names, brands and lines on the signs are invented.
