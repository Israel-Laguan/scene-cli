# Mining kit

Models for the lithium mines of Las Flores and the old mines of Vieja Las Flores. [The plan](MINING_KIT.md) lists all pieces and where their sizes come from. Nine are made as a test of the style, without simpler versions for a distance yet.

    python tools/mine_kit/pieces.py target/mine_kit [NAME...]
    python tools/mine_kit/look.py target/mine_kit target/mine_kit_pictures [pit plant NAME...]

The first needs numpy, scipy, pillow and the font DejaVu Sans Bold, the second Blender's `bpy`.

Units are metres, y is up and the front looks to +z. Materials are tiles that repeat in metres, so large pieces stay sharp. `pit-bench` and `haul-road` repeat every 24 m, `pipe-rack` and `conveyor-gallery` every 12 m. The next step of the pit goes 14.4 m back and 15 m up.
