# The kit of New Las Flores

Public works of the new city, from [the plan](../city_kit/NEW_CITY.md). Steps 1 and 2 are made: cable car, bus line and street pieces, and the towers and the plaza of the Financial District.

    python tools/new_city_kit/make.py target/new_city_kit [NAME...]
    python tools/new_city_kit/draw.py target/new_city_kit target/new_city_pictures [avenue roofs station plaza plaza-night NAME...]

The first needs numpy, scipy, pillow and the font DejaVu Sans Bold. The second needs Blender's `bpy`, and for its scenes the old kit in `target/city_kit_final` and the plants in `target/plant_kit`. The toolbox is that of [the mining kit](../mine_kit/README.md).

Units are metres, y is up and the front looks to +z. Everything stands on the 3 m grid of the old kit and has its curb of 0.15 m.

How pieces join:

- **Cable car**, along x: `cable-station-hall`, then `cable-station-end` 16.5 m further on +x, then a `cable-tower` about every 150 m with a `cable-span` between two. Cables are 6.4 m apart. They hang at 10.5 m in the station and at 24.6 m on a tower. The origin of `cable-cabin` is on the cable. The span has no piece from the station up to the first tower: use a thin cylinder.
- **Bus line**, along x: `bus-lane` is 12 x 3 m. `bus-station` is 6 m long in a strip of 6 m, ten make a station of 60 m, and `bus-station-ramp` is the entrance at -x. `metro-bus` has its doors on the left.
- **Street**: `cycle-track` takes the place of a strip of sidewalk. `bike-rack`, `bus-shelter`, `kiosk`, `street-bollards` and `car-charger` stand on the sidewalk. `shade-canopy` is a hexagon with sides of 14.5 m, so the next one stands 25.1 m away.

- **Towers**: walls are 3 m wide with their origin at the bottom middle of the wall line, as in the old kit, and corners are quarter circles in a tile of 3 x 3 m. A floor is 4 m high. `tower-lobby`, `tower-boutique`, `tower-entrance` (two modules wide) and `sky-garden` are 8 m. The white wave meets at every joint. `high_rise` in `draw.py` shows how to stack them. Mix `tower-wall-lit` among the others, about one in six.
- **Walkway**, along x: `raised-walkway` is 6 m long with its floor at 8 m, and `walkway-leg` stands below it every 12 or 18 m.
- **Plaza**: `kinetic-floor`, `pale-sidewalk` and `water-channel` are tiles of 3 x 3 m with their top at the curb, 0.15 m. Put `glow-tree`, `sensor-pole` and `light-banner` on top.

Pieces with light carry it in the file: `KHR_materials_emissive_strength`, and for the tree and the banner a picture of what shines. In a dark scene nothing else is needed.

Names, brands and lines on the signs are invented.
