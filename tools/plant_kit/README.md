# Plants of Las Flores

Plants that grow around Tacna, Peru, for [the land around Las Flores](../las_flores_map/README.md). Sizes come from the landscape reference of 1 January 2027, which lists its sources. Every texture is drawn from numbers. No photo goes into a file.

    python tools/plant_kit/plants.py target/plant_kit [NAME...]
    python tools/plant_kit/look.py target/plant_kit target/plant_kit_pictures [valley NAME... lods]

The first needs numpy, scipy and pillow, the second Blender's `bpy`. Each plant is a GLB file with two simpler versions for a distance. It has one mesh with two materials, `wood` and `leaf`. The leaf picture has holes (alpha mask, cutoff 0.4). The origin is where the plant leaves the ground, in metres, with y up.

| Made | Real plant | Where it goes |
|---|---|---|
| `molle-tree` | Molle, *Schinus molle* | Roadsides, farms and villages, below about 3500 m. 5 to 8 m apart |
| `canary-palm` | Canary palm, *Phoenix canariensis* | Rows on avenues and at farm entrances, 6 to 10 m apart. Vary the height by 20 % |
| `olive-tree` | Olive, *Olea europaea* | Groves near the sea, 7 x 7 or 8 x 8 m |
| `carrizo-cane` | Carrizo, *Arundo donax* | Along canals and field edges, a clump every 1.9 m |
| `maize-row` | Maize, 3 m of a row | Rows 0.8 m apart |
| `candelabro-cactus` | Candelabro, *Browningia candelaris* | Bare slopes, one every 30 to 100 m. In reality from 2000 to 3000 m |

## Next, in this order

1. Fields and water: oregano row, alfalfa patch, vine row, pájaro bobo, totora.
2. Town: clipped hedge, bougainvillea, date palm, fan palm, young and old molle, casuarina, eucalyptus.
3. Desert and river bank: huarango, air-plant band, lomas flowers, hairy cactus clump, sancayo.
4. High Andes: queñua, tola, ichu, yareta.

Las Flores has a forest in the west, which the real region does not. Its trees still need a decision.
