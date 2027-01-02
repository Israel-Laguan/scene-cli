# The kit of New Las Flores

Public works of the new city, from [the plan](../city_kit/NEW_CITY.md). Step 1 is made: cable car, bus line and street pieces.

    python tools/new_city_kit/make.py target/new_city_kit [NAME...]
    python tools/new_city_kit/draw.py target/new_city_kit target/new_city_pictures [avenue roofs station NAME...]

The first needs numpy, scipy, pillow and the font DejaVu Sans Bold. The second needs Blender's `bpy`, and for its scenes the old kit in `target/city_kit_final` and the plants in `target/plant_kit`. The toolbox is that of [the mining kit](../mine_kit/README.md).

Units are metres, y is up and the front looks to +z. Everything stands on the 3 m grid of the old kit and has its curb of 0.15 m.

How pieces join:

- **Cable car**, along x: `cable-station-hall`, then `cable-station-end` 16.5 m further on +x, then a `cable-tower` about every 150 m with a `cable-span` between two. Cables are 6.4 m apart. They hang at 10.5 m in the station and at 24.6 m on a tower. The origin of `cable-cabin` is on the cable. The span has no piece from the station up to the first tower: use a thin cylinder.
- **Bus line**, along x: `bus-lane` is 12 x 3 m. `bus-station` is 6 m long in a strip of 6 m, ten make a station of 60 m, and `bus-station-ramp` is the entrance at -x. `metro-bus` has its doors on the left.
- **Street**: `cycle-track` takes the place of a strip of sidewalk. `bike-rack`, `bus-shelter`, `kiosk`, `street-bollards` and `car-charger` stand on the sidewalk. `shade-canopy` is a hexagon with sides of 14.5 m, so the next one stands 25.1 m away.

Names, brands and lines on the signs are invented.
