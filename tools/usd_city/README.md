# A neighbourhood in USD

Vieja Las Flores around the last stop of Línea 1, made of the [street kit](../city_kit) and drawn with [threers](https://crates.io/crates/threers). An avenue with the raised metro and Terminal Vieja Las Flores, the market with its square, and houses on the first hill. [The map](../las_flores_map/README.md) says where it lies. New Las Flores gets [a kit of its own](../city_kit/NEW_CITY.md) and shares the train.

## The stage

| File | What it has |
| --- | --- |
| `city.usda` | About 18,000 pieces in one `PointInstancer`, the ground and the hill |
| `day.usda`, `night.usda` | `city.usda` with light, sky and nine cameras. The night has lamps, lit windows and open shops |
| `assets/NAME/NAME.usdc` | One piece as one `Mesh`, with its textures |

An asset has two variant sets. `lod` is `full`, `lod1` or `lod2`. `paint` is `turquoise`, `rose`, `ochre`, `lime` or `sky` for the walls, and only the full shape has all of them. Units are metres, Y is up, and a front looks at +Z.

Change a street in `make` of `city.py`, or the seed of `City` for other houses on the same plan.

## Make it

From the repository root, with `bpy`, `numpy`, `scipy`, `pillow` and `usd-core` in a virtual environment. Textures take about half an hour on four cores.

```bash
python tools/city_kit/detail.py target/city_kit_final
```

```bash
python tools/city_kit/detail.py target/city_kit_final/extras metro-track metro-train street-lamp utility-pole ficus robotaxi mototaxi metro-platform metro-platform-side metro-platform-end metro-access metro-name metro-totem metro-platform-roof metro-name-vieja
```

```bash
for p in rose ochre lime sky; do python tools/city_kit/detail.py target/city_kit_final/$p --paint $p --levels 1 shop-open shop-shutter shop-grille street-door corner-ground wall-window wall-balcony corner-upper parapet parapet-corner; done
```

```bash
python tools/usd_city/assets.py target/city_kit_final target/usd_city_stage
```

```bash
python tools/usd_city/city.py target/usd_city_stage
```

## Draw it

```bash
cargo run --release --manifest-path tools/usd_city/Cargo.toml -- target/usd_city_stage/day.usda target/pictures --camera Rooftops
```

Without `--camera` it draws all nine. It needs Vulkan, Metal or DirectX 12. Software Vulkan works, with about 10 seconds for a picture and 8 GB of memory, so draw one stage at a time.

## Limits

- No people.
- The edge of the plan is bare ground.
- threers 0.1.8 does not load the textures of instanced pieces and points a `DistantLight` down, so `src/main.rs` does both itself. It finds a texture by its file name, which is why no name is used twice.
