# Acting in a browser

[`browser/src/play/actor.ts`](../browser/src/play/actor.ts) plays a character in Three.js: a clip for the body, and hands, face, speech, gaze, feet, tails and wings on top, each with its own time. It needs no server and no Blender. The page `play.html` shows all of it.

```ts
import init from '../pkg/model_tools_browser.js'
import { Actor } from './play/actor.ts'

await init()
const ann = await Actor.load([['ann.glb', bytes], ...filesBesideIt])
scene.add(ann.scene)

ann.base('walk')
ann.gesture('L', 'point')
ann.reach('hand.R', cup, { ball: 0.04 })
ann.express({ happy: 0.6 }, { blink: true })
ann.speak([{ startSec: 0, endSec: 0.2, viseme: 'PP', weight: 0.9 }])
ann.look(camera)
ann.bend('tail.0', { wave: { sway: 30, hz: 1 } })

// The layers above start at 0, and the time of the page does not.
let start: number | undefined
renderer.setAnimationLoop(ms => { ann.update((ms - (start ??= ms)) / 1000); renderer.render(scene, camera) })
```

`Actor.load` takes a canonical actor as it is. It turns any other rig into one in memory, as [`plan_rig`](rig-modules.md) without options does, and refuses a rig that needs a choice. `ann.dispose()` frees the model and the WebAssembly memory.

## What you can ask for

| Call | What it does |
| --- | --- |
| `base(clip)` | The clip of the whole body. `null` is the rest pose. All other layers stay |
| `borrow(other, clip)` | Takes a clip from another actor |
| `clip(name, clip, { mask, additive, weight })` | One more clip, on the joints of its mask. A mask names modules (`wing.L.0`), controls (`hand.R`), joints, or a joint and everything below it (`Tail_1/*`). With `additive`, it adds how far it is from the rest pose |
| `gesture(side, pose)` | A [gesture](acting.md) of the fingers, fitted to the skin of that hand |
| `reach(limb, place, { ball, turn })`, `release(limb)` | A hand or a foot stays at a place, or follows an object. With `ball`, the fingers close around a ball of that radius |
| `express(mix)`, `speak(cues)`, `look(place)` | Face, mouth and gaze |
| `bend(module, { lift, sway, wave })` | Tails, wings, extra limbs and other chains, in degrees from the first joint to the tip |
| `play(layer, score)` | A whole score of [Il Teatrino's format](acting.md), without its grip |
| `can(what)` | What this model does with a request, and why it is less than that |

Calls that depend on the model return `{ supported, uses, reason }`. **Nothing is faked.** A hand without fingers takes things with its `wrist`, a model without eyes looks with its `head`, and everything else that is missing does nothing and says why.

Each entry of `ann.layers` has `enabled`, `weight` and a `clock` with `play()`, `pause()`, `seek(seconds)` and `speed`. `ann.reached` says how far each contact missed, and `ann.conflicts` lists joints that several clips want.

Speech needs the times of its visemes. Making them from sound is not part of this.

## Who wins

Every frame starts from the rest pose and does the same steps. A later step has the last word:

1. The base clip.
2. More clips, in the order in which they were added. If two masks have the same joint, the later one gets it, as far as its weight goes.
3. Tails, wings and other chains.
4. Gestures. They only have the fingers. A hand that holds a ball keeps its fingers for it.
5. Contacts, first hands and then feet. An arm has the shoulder, the elbow and the wrist, so clips cannot pull the hand away.
6. Expressions, then speech, which takes the mouth and closes the jaw as it needs.
7. Gaze: neck and head, then the eyes. If the arms hang on the neck, only the head turns.

The time of a layer is worked out from when somebody last touched it, and never added up. So nothing drifts, seeking back gives the same frame, and a layer that is switched off leaves nothing behind.

## The border to WebAssembly

Three.js reads the file and draws it. TypeScript samples clips and chains. Steps 4 to 7 are the Rust code that scene-cli renders with, in [`stage.rs`](../crates/model-tools/src/stage.rs). For each frame, one call takes:

- `moment`: JSON with the layers that act (`score`, `seconds`, `weight`, `seed`, and in `seen` the places that its gaze follows) and the contacts;
- `locals`: translation, rotation (XYZW) and scale of each node of the file, as 10 numbers of 32 bits, changed in place;
- `weights`: the weights of all face shapes, changed in place.

It returns what became of the contacts. Places are in the frame of the model, in metres.

## Compared with the renderer

`crates/ragatta-runtime/tests/browser_samples.rs` writes down what the renderer shows, and `browser/test/acting.test.ts` has to come to the same joints and weights. Both run in CI. The limit is 2e-5 for metres, parts of a quaternion and weights, and 0.1 mm for an arm.

| | Largest difference |
| --- | --- |
| Rocketbox avatar: both hands, expression, blinks, speech and gaze as five layers, against one score. 7 moments, backwards and forwards | 7.8e-7 |
| Winged creature: its clip at 6 moments, in loops 1, 2 and 8, and after pauses | 5.8e-7 |

The samples have 6 digits. After a change to the acting, write them again and look at the difference:

```bash
UPDATE_BROWSER_SAMPLES=1 cargo test --workspace --test browser_samples
```

**Not the same as the renderer:** `borrow` keeps how far joints turn from their rest. A [shared clip](canonical-rig.md) also makes the bones point the same way as in the source. The spine of a Rocketbox avatar, which stands differently at rest, is up to 13 degrees apart for that.

## Which model can do what

| | Clips | Gestures | Holding | Face and speech | Gaze | Chains |
| --- | --- | --- | --- | --- | --- | --- |
| Rocketbox avatar | yes | yes | fingers | yes | eyes and head | |
| Mannequin | borrowed | | wrist | | head | |
| Ogre without fingers, or with finger joints that move no skin | yes | | wrist | | head | |
| Winged creature | yes | | wrist | | head | wings |
| Tailed creature | yes | | wrist | | head | tail |
| [African Female Rigged with Mouth Morphs](https://sketchfab.com/3d-models/african-female-rigged-with-mouth-morphs-ffd218c1ae864283b8d72394acdb4c45) by Dale.Nolan, CC Attribution | a still pose, others borrowed | yes | fingers | no | eyes and head | |
| [Ogre Character](https://sketchfab.com/3d-models/ogre-character-676c3e1fb1154768b4f99410c38ea00f) by Snackwacko, CC Attribution | yes, 4 | | wrist | no | head | |
| [The Winged Huntress](https://sketchfab.com/3d-models/the-winged-huntress-11268b10989246c981d872849cc8bb8e) by Marcus Rain Skoog, CC Attribution | yes, 1 | yes | fingers | no | eyes and head | wings and cape |

The creatures are synthetic and run in CI. The last three are the human, ogre and huntress of Rig Lab. They were tried by hand in `play.html` and are not part of this repository.

Chrome was tried. The page needs WebGL 2 and WebAssembly. KTX2 textures and materials of the old extension `KHR_materials_pbrSpecularGlossiness` are not shown, and the page says so. If the textures of a model are in a folder, choose the folder.

### The three models of Rig Lab

No notes of the original observations are known, so there was nothing to compare with. This is what was seen with the glTF downloads of Sketchfab.

| | Human | Ogre | Huntress |
| --- | --- | --- | --- |
| Opens as downloaded | yes | no, its rest pose is not its bind pose | no, her joint names are not known, and her rest pose is not her bind pose |
| What was done before | nothing | the joints were put into the bind pose, outside scene-cli | the same, and [options](rig-modules.md) that name 17 controls, 30 finger joints, 2 eyes and the cape |
| Largest difference of the copy, at rest and in clips | 0.0002 mm | 0.005 mm and 0.12 mm | 0.0003 mm |
| SHA-256 of the archive | `ffab5b3e171b76709b2743f29d5bc84a307dcf8ad28a905754387a35c1854f25` | `3472816d7b8e60d6dbfc8f559be3658b5468a20c274c50caed535be4fd5bdcd6` | `e5ee6ebb15b0561655613db87d4eca3c63a5901689a88d562347218e567aceca` |

On all three, a hand stayed at its place while the clip changed, and stopped at full length when the place was too far away. Each layer moved only its own joints. Switched off, it left the exact pose of the clip, also after 120 switches. Switching to another model and back worked.

What the files themselves do not allow:

- **Human:** the download has no face shapes, despite its name, so there is no expression and no speech. Its one clip is a still pose. Its materials are of the old extension, so it is white in the page, and all of them are transparent, so some gaps show between fingers and clothes.
- **Ogre:** no finger joints, no eye joints and no face.
- **Huntress:** five face shapes without names, so only her clip can use them. Nearly all of each wing follows its first joint, so wings turn as one piece. 112 vertices of her hair have no weights and stay behind when she moves.

## How fast

On the machine that built this, with Node 24, without drawing:

| | |
| --- | --- |
| Open the avatar | 45 ms |
| Fit a gesture to the skin, once for each hand and gesture | 63 ms |
| One frame of the avatar with everything above | 0.10 ms, and 0.24 ms at the 99th percentile |

```bash
cd browser && node bench/acting.ts
```

## Limits

- A grip of a score needs its prop, handles and handoffs in the scene, so only the renderer plays it. Here a hand holds a ball.
- A hand cannot go where the arm does not reach. It stops at full length, and `outOfReach` says so.
- Knees bend the way the clip has them. There is no floor.
