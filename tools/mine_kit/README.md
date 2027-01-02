# Mining kit

Models for the lithium mines of Las Flores and the old mines of Vieja Las Flores. [The plan](MINING_KIT.md) lists all pieces and where their sizes come from. All 58 are made. Most have one or two simpler versions for a distance (`-lod1`, `-lod2`), which the toolbox makes by itself.

    python tools/mine_kit/pieces.py target/mine_kit [NAME...]
    python tools/mine_kit/look.py target/mine_kit target/mine_kit_pictures [pit plant works old NAME...]

The first needs numpy, scipy, pillow and the font DejaVu Sans Bold, the second Blender's `bpy`.

Units are metres, y is up and the front looks to +z. Materials are tiles that repeat in metres, so large pieces stay sharp. `pit-bench` and `haul-road` repeat every 24 m, `pipe-rack` and `conveyor-gallery` every 12 m. The next step of the pit goes 14.4 m back and 15 m up.

The pieces are in `pieces.py`, `mine_pit.py`, `mine_plant.py` and `mine_old.py`, and what they share is in `solid.py`.

How pieces join:

- `pit-corner` and `haul-curve` are quarter turns that fit `pit-bench` and `haul-road`. A road that climbs is a `haul-road` tilted by 10 percent.
- `dump-slope`, `tailings-dam`, `tailings-beach` and `leach-strip` repeat every 48 m, `mill-shed` and `old-works-shed` every 24 m.
- `mine-track`, the wagons, `truss-bridge` and `viaduct-tower` have the gauge of the metro, 1.435 m. Rails are 0.67 m above the bottom of the track.
- `timber-gallery` joins every 3 m and is only for views from inside.
- `outdoor-stair` climbs 6 m in 12 m. `company-block` stands beside it.
