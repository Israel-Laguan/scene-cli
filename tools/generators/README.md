# Generated bodies, clothes and props

These scripts make canonical humanoids without Blender and without source models. The files contain only generated geometry and textures. Use Python 3.11 or newer.

From the repository root, in a virtual environment:

```bash
python -m pip install -r tools/import/requirements.txt
cd tools
python -m generators.gen_canonical_v1 --out ../target/generated/models/canonical
python -m generators.props --out ../target/generated/models
```

This takes about a minute and writes about 115 MB. Add `--body chibi` to make only that body and the adult, and repeat it for more bodies. Keep the output out of Git. A folder from an earlier run is made again: `archetypes`, `highpoly`, `midground`, `hair` and `face` are replaced, and models that you added beside them stay. A folder with other files is refused, and so is one whose first run was interrupted.

## What you get

`catalog.json` lists everything. Its paths start at the folder that holds `models`.

- **18 bodies** from `baby` to `gigantism`. The default is the adult, `mannequin`. Each body has a low-poly, a midground and a high-poly package with two mesh levels and a billboard.
- **Four garments for each body and package**: tunic, jacket, shorts and trousers. A garment fits only the body it was made for.
- **Hair, beards, eyes, mouths, noses, brows and effects**, fitted to the head of the adult. Other heads have the same shape at the `head_scale` in their tag.
- **Props**: a baton and a phone for `hand_r`.

Six bodies (`young`, `adult`, `old` and their female versions) have morph targets for build, waist and face shape. Their clothes have the same build targets.

Every mesh uses the 17 joints of the [canonical rig](../../docs/canonical-rig.md) with identity rest rotations. A body is cut into eight meshes, `body_head` to `body_feet`. The tag of a garment names its `slot` and the regions it hides (`hide_body_regions`). `rig.palm_depth_m` says how far the lowest skin of the palm is below the hand joint.

## Use one in a scene

Import a body with `import_asset`, then dress it with `fit_garments` and files from the same body and package. The tags name the slot and the variant. The joints and inverse binds of both files decide whether it fits, within 0.001. `upsert_assembly` does the same by hand, with each garment as a `skin` component.

A worn garment hides the meshes that its `hide_body_regions` name, and they are back when it is gone. For a body without such meshes, declare regions under `bodyRegions` and name them in `hideRegions` of the garment. A region is a list of `{mesh, primitive, vertices}`.

A socket of a placement can use a name from the tag as its joint: `hand_r`, `hand_l` or `head_top`. The prop then gets the place and the size that suit this body.

A high-poly body has two pairs of hands in the same place, `body_hands` and `body_hands_fingers`. The plain one shows. To choose, make a slot of `node` components, each with the `provenance` that garments also need:

```json
"hands": {"variants": {
  "fingers": {"kind": "node", "node": "body_hands_fingers", "provenance": {"author": "…", "sourceUrl": "…", "version": "1", "license": "CC0-1.0"}},
  "simple": {"kind": "node", "node": "body_hands", "provenance": {"author": "…", "sourceUrl": "…", "version": "1", "license": "CC0-1.0"}}
}}
```

Limits:

- The jacket and the trousers of `female_herculean` cross at the hip. Il Teatrino has the same overlap.
- The hands have no finger joints.

## Verify

```bash
cd tools
python -m unittest generators.test_package generators.test_body_parts generators.test_face_parts
```

The tests generate five bodies into a temporary folder.

- `test_package` checks slots, masks, sockets, bind matrices and the catalog.
- `test_body_parts` compares places, weights, normals and morphs at the seams, and the palm depth in the tag with the mesh, within 2 mm.
- `test_face_parts` checks that eyes, mouths and hair lie on the skin in every face shape.

The scripts come from Il Teatrino `6309cab`. The complete output, 544 files, and both props matched it byte for byte with NumPy 2.5.5 and Pillow 13.0.0. Other versions can encode images differently.

## Look at them

From the `tools` folder, with a built scene-cli and `pillow`:

```bash
python -m rendering.mannequin_sheets ../target/generated/models/canonical ../target/sheets --quality midground --sheets bodies faces
```

The sheets are `heads`, `shapes`, `faces`, `eyes`, `mouths`, `hair` and `bodies`. After a change, draw them again elsewhere, and `mannequin_sheets compare BEFORE AFTER OUT` puts both side by side. A person has to judge them.
