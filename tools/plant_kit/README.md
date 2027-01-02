# Plants of Las Flores

Plants that grow around Tacna, Peru, for [the land around Las Flores](../las_flores_map/README.md). Sizes come from the landscape reference of 1 January 2027, which lists its sources. Every texture is drawn from numbers. No photo goes into a file.

    python tools/plant_kit/plants.py target/plant_kit [NAME...]
    python tools/plant_kit/look.py target/plant_kit target/plant_kit_pictures [valley NAME... lods]

The plants are in `plants.py`, `fields.py`, `town.py` and `wild.py`, and what they share is in `grow.py`. The first command needs numpy, scipy and pillow, the second Blender's `bpy`. Each plant is a GLB file with two simpler versions for a distance. It has one mesh with up to two materials, `wood` and `leaf`. The leaf picture has holes (alpha mask, cutoff 0.4). The origin is where the plant leaves the ground, in metres, with y up.

| Plant | Real plant | Where it goes |
|---|---|---|
| `molle-tree` | Molle, *Schinus molle* | Roadsides, farms and villages, below about 3500 m. 5 to 8 m apart |
| `canary-palm` | Canary palm, *Phoenix canariensis* | Rows on avenues and at farm entrances, 6 to 10 m apart. Vary the height by 20 % |
| `olive-tree` | Olive, *Olea europaea* | Groves near the sea, 7 x 7 or 8 x 8 m |
| `carrizo-cane` | Carrizo, *Arundo donax* | Along canals and field edges, a clump every 1.9 m |
| `maize-row` | Maize, 3 m of a row | Rows 0.8 m apart |
| `candelabro-cactus` | Candelabro, *Browningia candelaris* | Bare slopes, one every 30 to 100 m. In reality from 2000 to 3000 m |
| `oregano-row` | Oregano, 3 m of a row | Rows 0.4 m apart. In reality on terraces from 2500 m |
| `alfalfa-patch` | Alfalfa in flower, 3 x 3 m | Fields, side by side |
| `vine-row` | Vines on wires, 3 m of a row | Rows 3 m apart |
| `pajaro-bobo` | Pájaro bobo, *Tessaria integrifolia* | Damp gravel of the river bed, in thickets |
| `totora-reed` | Totora, *Typha domingensis* | Shallow water at the coast and in drains |
| `clipped-hedge` | Clipped hedge, 3 m | Parks and medians, in a row |
| `bougainvillea` | Bougainvillea, *B. glabra* | House fronts. The wall is the plane behind it |
| `date-palm` | Date palm, *Phoenix dactylifera* | Avenues |
| `fan-palm` | Fan palm, *Washingtonia robusta* | Singles near the coast |
| `molle-young`, `molle-old` | Molle, two other ages | As the molle |
| `casuarina` | Casuarina | Windbreaks, 3 to 4 m apart |
| `eucalyptus` | Eucalyptus | Farm edges and groves |
| `huarango` | Huarango or yaro, *Acacia macracantha* | Dry river banks, open groups |
| `air-plant-band` | Air plant, *Tillandsia* | Sand slopes that face the sea, 630 to 1300 m, in bands that cover a quarter of the ground |
| `lomas-flowers` | *Nolana* | Coastal hills, 150 to 1000 m, June to October only |
| `hairy-cactus` | *Oreocereus* | Stony slopes |
| `sancayo-cactus` | Sancayo, *Corryocactus brevistylus* | Rocky slopes, 2400 to 3500 m |
| `quenua-tree` | Queñua, *Polylepis rugulosa* | 3050 to 4226 m, 3 to 5 m apart or more |
| `tola-shrub` | Tola, *Parastrephia* | High plain, 1 to 3 m apart |
| `ichu-grass` | Ichu, *Jarava ichu* | High plain, 0.5 to 1.5 m apart |
| `yareta-cushion` | Yareta, *Azorella compacta* | Boulders, 3800 to 4900 m |

The Andes on the map of Las Flores are lower than the real ones, so the plants of the heights go by zone there, not by metres.

Las Flores has a forest in the west, which the real region does not. Its trees still need a decision.
