# The old squares

A plan for the town squares of Las Flores 2077: churches, town halls, parks, shops and sellers. It comes from a reference PDF of 2 January 2027 with 29 subjects in small towns of Latin America. Its photos are only for looking at: nothing of them goes into a texture, and no piece copies one real building, costume or image of a saint. All 50 pieces are made, and an old bridge, in [`tools/square_kit`](../square_kit).

## The idea

A square is one open block with everything on it: an old church, the town hall, big trees, sellers, taxis and cables. Nothing is a museum and nothing is a ruin without people. Old and new stand in one row, and every repair has its own colour. In 2077 it is the same church and the same square, with more shade, more cables, batteries and sensors.

## Three squares

| Square | In the lore | Church | Look |
|---|---|---|---|
| Vieja Las Flores | Historic churches and old municipal buildings, plazas with music and dance | Painted, with two towers that are not equal | The full square, 63 x 42 m, with town hall and arcades |
| San Pedro de los Pescadores | A plaza with benches, flowers, market stalls and a statue of Saint Peter, a small bell tower, stained glass | Adobe, low and thick, whitewash that runs off | A small square, 42 x 42 m, dry ground, fish sellers |
| Iglesia Vieja, Central District | The small church of the camp of the workers who built the city in the 2030s, still active | Timber and tin, made by builders from what the site had | A church alone between newer houses |

The lore has two versions of Iglesia Vieja: `central.md` says workers' camp of the 2030s, and `red_district.md` says colonial settlement. This plan follows the first.

## Sizes

| What | Real size | On our grid |
|---|---|---|
| Edge street | 9 m from house to house | 3 m walk, 6 m road |
| Village church | nave 7.5 to 18 m wide | 9 m wide, tower 3 m square |
| Painted church | towers 16 to 20 m | 18 m wide, 18 m high |
| Town hall | floors up to 4 m, clock at 14 m | 4.5 m and 3 m floors, tower 15 m |
| Arcade | 3.0 m deep, 4.0 m high, bays of 3.6 m | 3 m deep, bays of 3 m |
| Old house | eaves at about 6 m, walls 0.4 to 1 m thick | 6 m wide |
| Bandstand | 9 m across, base 1.6 m | 9 x 9 m, base 1.5 m |
| Town letters | 1.25 x 0.90 x 0.40 m | the same |
| Minibus, pickup | 5.9 x 1.95 m, 5.3 x 1.86 m | the same |

Widths stay on 3 m. Old eaves and doors float by 0.2 to 0.5 m, and old walls lean.

## Pieces

**Step 1, churches (8):** `church-adobe`, `church-two-towers`, `church-tin`, `parish-brick`, `atrium-wall`, `atrium-gate`, `church-steps`, `chapel-cross`

**Step 2, the square (14):** `square-path`, `square-centre`, `square-bed`, `tree-bed`, `bandstand`, `lobed-fountain`, `bust`, `saint-peter`, `flagpoles`, `town-letters`, `iron-bench`, `globe-lamp`, `cobble-street`, `broken-street`

**Step 3, the row (12):** `town-hall`, `town-hall-new`, `arcade-stone`, `arcade-timber`, `balcony-house`, `mud-house`, `three-shops-house`, `corner-shop`, `broken-house`, `brick-block`, `old-theatre`, `cable-knot`

**Step 4, sellers and fiesta (16):** `blanket-market`, `fish-blanket`, `grill-cart`, `food-table`, `umbrella-stall`, `cloth-stall`, `beer-tent`, `cargo-tricycle`, `shoeshine-chair`, `balloon-seller`, `rack-pickup`, `old-jeep`, `minibus`, `fireworks-tower`, `fiesta-stage`, `small-wheel`

That is 50 pieces. Already made, so not again: mototaxi, utility pole, water tank, market stalls, ficus, pepper tree, palms, clipped hedge, bougainvillea.

## Always

- A coloured base band on every wall, chipped and damp. Plaster falls from the lowest metre first, and shows mud brick.
- Signs are flat boards over the door or paint on the wall. None on a roof.
- Roofs sag, in two or three materials. Stones lie on the tin.
- Cables cross in front of everything, also of the church. Two clock faces show different times.
- At least three kinds of ground in one view.
- Night is orange and warm, with some cold white. No neon here: that belongs to the new city.

## Never

- Spanish or Italian palaces, gothic spires, houses all freshly painted, green lawns.
- Real brands, parties, badges or town names.
- Faith or market people as decoration. Objects of both are fine.
