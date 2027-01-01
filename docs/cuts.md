# Cuts and takes

A cut stores what differs from the scene. One actor can stand elsewhere, wear something else, act differently or have another colour in each cut, and changing one cut never changes another. A value that a cut does not set comes from the scene.

Everything here is optional in the scene file. Files without it load and save as before. Older versions of this program refuse files that use it.

## What a cut sets

Each anchor, `start` and `end`, has a camera, `placements` by id and `lights` by id.

| Field of a placement | Between the anchors |
| --- | --- |
| `transform`, `morphWeights`, `animTimeSec` | Interpolated |
| `visible`, `poseOrAnim`, `sockets`, `lookAt`, `aimAt`, `contacts`, `faceClip`, `score`, `poseVariation` | Switch in the middle |
| `materialOverrides`, `assemblyChoices` | Switch in the middle. Slots that are not named keep those of the placement |

Set both anchors to change a whole cut. A [score](acting.md) of a cut plays from its own `timeSec`, like one of the placement, and so does a [face clip](ai-api.md#face-clips).

`change_cut` changes several settings at once, as one undo step or not at all:

```json
{"id": "wide", "expect": "5f0c…", "changes": {
  "durationFrames": 48,
  "both": {"camera": {"verticalFovDeg": 30}, "placements": {"Anna": {"poseOrAnim": "walk", "score": null}}},
  "end": {"placements": {"Anna": {"transform": {"pos": [2, 0, 0]}}}}
}}
```

- `both` stands for `start` and `end`. What one of them says as well wins over it.
- `null` takes a value from the scene again. To say that an actor looks at nothing in this cut, use `set_cut_override` with `"look_at": null`.
- Parts of a `transform` that are not given stay as the cut or the scene has them.
- `expect` is the `fingerprint` from `inspect_cut`. If the cut shows something else by now, nothing is changed.

### Lens

A camera has `focalLengthMm` and `sensorHeightMm`. The vertical field of view is `2·atan(sensorHeightMm / (2·focalLengthMm))`, and `verticalFovDeg` in `change_cut` or `vertical_fov_deg` in `set_camera` sets the focal length for one.

Between the anchors, the focal length changes evenly. With `"zoom": "angle"` the field of view does. The first and last frame are the same either way. In between, the two can differ by several degrees.

## Order, copies and names

- `order` says where a cut is in the film. `move_cut` changes it, and only for the cuts that need another number. `list_cuts` has the order with `startsAtFrame`.
- `clone_cut` puts the copy at the end, or right behind the first one with `behind`. Notes and takes stay with the first.
- `clone_placement` with `with_cuts` also copies what every cut says about an actor: its overrides and `placement_path` beats, moved by the same `offset`. Object clips and shared actions have fixed places, so they are only listed under `notCopied`. The copy holds no prop.
- `change_cut`, `spread_cut`, `move_cut`, `label_cut`, `note_cut` and the four tools for takes take the id of a cut, or a name that only one has. Inside their settings, placements can have names too. The scene stores the id. All other tools, such as `capture_still` and `render_sequence`, need the id.

`spread_cut` gives settings of one cut to others. The first call lists every old and new value and a code. The same call with `confirm` makes the changes as one undo step, and is refused if anything changed in between. A setting that the first cut has from the scene is cleared in the others too.

## Labels and notes

`label_cut` adds and removes labels. A line in the `notes` of a cut that starts with `[ ]` can be ticked, and `[x]` is done. A frame at its end, as in `[ ] fix the hand @48`, says where. `note_cut` changes one line and no other.

`list_cuts` finds cuts by `label` and `text`. `search_scenes` does it in all scene files below a directory.

## Takes

**`capture_still` with `take: true` keeps the whole cut as a take:** every value that it shows, whether it comes from the cut or from the scene. Later changes never reach a take.

| You want to | Use |
| --- | --- |
| Take a photo that you can come back to | `capture_still` with `take`. If a take shows the same, the photo goes to that one |
| Go back | `load_take`. `keep` first keeps the settings that are in no take yet |
| Start again from the scene | `load_take` with `from_scene`. Camera, beats and who is in shot stay |
| Pick the good one | `mark_take` with `chosen` |
| Leave one out of contact sheets | `mark_take` with `hidden`. Nothing is deleted |
| See what is in one, and what changed since | `inspect_take`. `check_files` also reads the photos and the files of the models |
| See what differs between two | `compare_takes`. `out_path` writes both photos side by side |
| See the whole film | `export_contact_sheet` with `from_takes` |

- **A photo of a take never replaces a file.** Without `out_path` it is `takes/<cut>-<number>.png` below the output directory. Undo and `remove_cut` leave the picture on the disk.
- **Going back changes only this cut.** If the scene has another value by now, the cut gets the old one as its own. `problems` says what a cut cannot set: another model, group or light, a placement that is new or gone, a socket or target that needs one that is gone, or a pose, clip or action that was edited. Everything else comes back.
- Work on an actor that is not in the cut does not make its takes look old, unless something in the cut refers to it.
- Numbers are not used again while the program runs, also after undo.
- Takes are in the scene file under `takes`, by cut id, and photos by their path below the output directory. Many takes make that file and the answer of `get_scene` large. Models, textures and clips are not in a take. `check_files` compares their checksums.

## Object clips

`upsert_object_clip` stores a keyed move in the scene, and an `object_clip` beat plays it in a cut:

```json
{"id": "door", "clip": {"durationSec": 1.5,
  "rot": {"interpolation": "cubic", "keys": [{"atSec": 0, "value": [0, 0, 0, 1]}, {"atSec": 1.5, "value": [0, 0.7071, 0, 0.7071]}]}}}
```

```json
{"cut_id": "wide", "beat": {"kind": "object_clip", "id": "open", "startFrame": 12, "endFrame": 60, "placementId": "door", "clipId": "door", "startSec": 0}}
```

- `pos`, `rot` (a quaternion) and `scale` each have their own keys, `linear`, `cubic` or `step`. A part without keys stays as the cut has it. Places are in the group of the placement.
- `startSec` is the time in the clip at `startFrame`. `speed` counts from there. At its end a clip stops, or starts again with `repeat`.
- A keyed move does nothing outside of the frames of its beat.
- Beats of one placement act in their order, so a later path or clip wins.

## Changing a pose inside a cut

`poseOrAnim` of an anchor switches in the middle of a cut. A `pose` beat changes it at any frame, and can fade:

```json
{"cut_id": "STOP", "beat": {"kind": "pose", "id": "stop", "startFrame": 24, "endFrame": 47, "placementId": "man",
  "poseOrAnim": "canonical:pose/stand", "fadeFrames": 12, "contacts": [{"limb": "leftFoot", "target": [0.078, -0.005, 1.0106]}]}}
```

- From `startFrame` to `endFrame` the actor shows `poseOrAnim`. A clip starts at `startSec`. After the beat, the actor is as without it.
- Over the first `fadeFrames` frames the new pose fades in over what the actor showed before `startFrame`. An old clip plays on, even if its own beat or the first half of the cut ends meanwhile. 0 switches at once.
- **Only shared poses and clips can fade**, `canonical:pose/<id>` and `canonical:clip/<id>`, and only without keys, bone overrides and a `rootOffset`. Import a model's own clip with `import_canonical_clip` first. Without a fade, every pose and clip works.
- `contacts` replace those of the actor while the beat is active, and `[]` turns them off.
- Pose variation, scores, `lookAt`, `aimAt`, contacts and face weights come after the fade.

**To stop a walk without sliding feet,** start the fade when a foot has just landed, and let the `placement_path` end halfway through the fade. Then hold that foot with a contact. To find its place, give the beat a contact with `"weight": 0` and any target. That moves nothing, and `frame_report` at `startFrame` shows the foot under `contacts` as `achieved`. Use that as the target, without the weight.

[`walk-to-stand.scene.json`](spikes/walk-to-stand.scene.json) is an example, and [this sheet](spikes/walk-to-stand.png) shows it with a switch, a fade and a contact.

## Contacts for a part of a cut

A contact puts a hand or a foot on a place. With `startFrame` and `endFrame`, both inclusive like those of a beat, it holds only in these frames of the cut:

```json
{"id": "wide", "changes": {"both": {"placements": {"Anna": {"contacts": [
  {"limb": "leftHand", "target": [0.3, 0.8, 0.4], "startFrame": 12, "endFrame": 40, "fadeFrames": 6}]}}}}}
```

- Outside of these frames the contact does nothing, and with `floorY` it does not shift the body either. Without `startFrame` it holds from the start of the cut, and without `endFrame` to the end.
- `fadeFrames` grows the weight over the first frames of the range and shrinks it over the last ones. An edge that is not given does not fade. Without `fadeFrames`, the limb jumps at the edges.
- A range that ends before it starts is refused. So is one that is too short for its fades, and a fade with `floorY`.
- Use `both`, because `contacts` switch from one anchor to the other in the middle of the cut.
- Several contacts can use one limb one after the other. In a `pose` beat, a contact needs both the frames of the beat and its own, which also count from the start of the cut.
- A contact of the scene counts its frames in each cut. It does nothing where no cut is shown.

## Where elbows and knees point

An arm or a leg can bend to any side while its hand or foot stays. By default, a contact bends elbows to the back of the actor and knees to the front. It can say otherwise, with one of these:

- `pole` is a direction in the world. `[0, -1, 0]` is down, also when the actor turns.
- `poleAt` is a place in the frame of the actor: in metres from its position, along its own axes. It goes along when the actor turns or moves. The size of the actor does not change it.

```json
{"id": "wide", "changes": {"both": {"placements": {"Anna": {"contacts": [
  {"limb": "leftHand", "target": [0.3, 0.8, 0.4], "poleAt": [1, 1, 0]},
  {"limb": "rightFoot", "poleAt": [-0.5, 0.5, 1]}]}}}}}
```

- Without a `target`, the hand or foot stays where the pose has it and keeps its turn. Only the elbow or knee moves, like that of the right leg above. Such a contact needs `pole` or `poleAt`, and cannot have `floorY`.
- `weight`, `startFrame`, `endFrame` and `fadeFrames` work as for other contacts.
- The elbow or knee turns to that side as far as the length of the limb allows. It does not go to the place itself.
- A straight limb has no side. Without a `target` nothing moves then, and `frame_report` says `outOfReach`. The same happens if the place is on the line from the shoulder to the hand, or from the hip to the foot.
- Contacts act in their order. On one limb, put the one without a `target` after the one with it.
- A [grip](acting.md#grips) comes after contacts and places the elbow of its arm itself.

## For a video editor

`export_otio` writes the film as [OpenTimelineIO](https://opentimelineio.readthedocs.io/), with one clip for each cut at the frame rate of the scene. Lines of the notes with a frame are markers, red if they are open and green if they are done.

A clip has pictures if `render_sequence` made them with `record: true`. That can take several calls for a long cut. They count only if every frame is there and unchanged, the cut shows the same now, and its models are the same files. Otherwise the clip is empty, and `withoutFrames` says why. The paths are relative, so move the file together with the pictures.

### The whole film at once

```bash
scene-cli film --scene scene.json --pass pbr --out-dir film
```

It draws every cut in the order of the film, records the frames and writes the timeline. `--from CUT` starts later. Then `tools/rendering/encode.py` makes a silent video from the timeline, or from one `.sequence.json`. It needs ffmpeg, and refuses a cut whose frames are missing or changed:

```bash
python3 tools/rendering/encode.py film/SCENE-1.otio film.mp4 --height 720
```

If `render_sequence` stops, the frames before stay whole and recorded, and a later call with `from` adds the rest. The error says how many there are. Frames that are drawn again leave the record first, so it never describes other pictures. If a model file changed in the meantime, nothing is recorded.

## Finish and sheen

`set_post_process` finishes the pictures of the scene, and `postProcess` in `change_cut` those of one cut:

| Field | Meaning |
| --- | --- |
| `preset` | `none` (default), `portrait`, `cinematic`, `action` or `stylized`. The other fields replace its values |
| `apertureFStops` | Depth of field, from 0.5. Smaller blurs more, and 0 is off |
| `focusM` | Metres to what is sharp. The target of the camera if omitted |
| `bloom`, `vignette`, `vignetteSmoothness`, `chromaticAberration` | Glow, darker corners and how soft they are, and colour fringes up to 0.05 |
| `shutterDeg` | Motion blur: how long the shutter is open. 180 is usual in films, 360 is a whole frame and 0 (default) is off |
| `shutterSamples` | How many moments of that time are averaged, 2 to 64 (default 16) |

A cut with `{"preset": "none"}` has no finish, whatever the scene has. Depth and semantic pictures never have one.

**Motion blur** is only in the `pbr` pictures of a cut, and no preset turns it on. Everything that moves evenly is blurred: actors, faces, cameras, lights, shadows and particles. Something that switches at a frame does not show both sides. Only a step or the start of a new round inside a model's or shared clip, in the keys of a pose, or of a repeated object clip can. The blur lies around the frame, so it fits the sharp `cel`, `depth` and `mask` pictures. At the first and last frame it is half as long.

Each moment takes as long as a whole picture, so 16 of them take about 16 times as long. Moments in a row that are the same are drawn once. A clip that plays counts as a change, also if nothing moves. If a fast edge shows steps, use more samples. Use fewer, or none, for a preview.

**A sheen** is a rim light and soft scatter on one material. Set `<slot>:sheen` in `material_overrides`, for example `{"skin:sheen": "studio_matte"}`. The others are `warm_sss`, `rim_hero` and `none`. It goes on top of a colour or texture of the slot. The live view of other programs does not show it.

Scenes with a finish or a sheen are refused or misread by older versions of this program.

## Cleaning up

Undo does not reach the disk, so photos stay when their take is gone. `clean_files` finds pictures of the open scene that nothing uses:

- photos of takes that are gone, and sets that no take has
- recorded sequences that a newer one with the same frames replaces, unless they show a cut or a take as it is now
- sequences with missing frames whose cut shows something else by now

The first call lists them with a code. The call with that code moves them to `.trash` in the output directory. `empty_trash` deletes them in the same two steps.

**In doubt a file counts as used.** Only pictures with a record of this scene count, and only if they are as they were written. That leaves out plain photos and everything from before there were records. A name in the open scene, or in any scene or `.otio` file beside the scene file, in the output directory or in `scene_dirs` keeps a picture. So does a path in a timeline that leads to the folder of a sequence, and a texture of a model that one of them names. The scene has to be saved. If one of these folders or models cannot be read, nothing is moved or deleted. What a take or a file names again is never deleted, and `usedAgain` lists it.

**Check `missingModels` before you confirm.** A model that is not there cannot say what it uses, so its textures can be in the list.

## Coming from Il Teatrino

| There | Here |
| --- | --- |
| Name of an actor, or `SceneNodeId` | Id of the placement |
| `IlTeatrinoCut` eye, target | `start.camera` and `end.camera`: `pos`, `target` |
| `start_fov`, `end_fov` without a lens | `verticalFovDeg` in `change_cut`, with `"zoom": "angle"`. An angle of up to 1 means 45 at the start, and the start's own at the end |
| `IlTeatrinoLens` lengths and roll | `focalLengthMm`, `sensorHeightMm`, `rollDeg` |
| `follow_*`, `shake_*`, `seed` | Beats `camera_follow` and `camera_shake`, and `deterministicSeed`. For the same shake at 30 frames a second, call the beat `lens_shake` and multiply its frequency by 1.25: the source counts it at 24 |
| Track `start`, `end` | `transform` at both anchors |
| Track `via`, `via_t` | An object clip with three keys |
| Track `start_sec`, `end_sec` | `animTimeSec` at both anchors |
| `character.performance` | `score` at both anchors |
| `wardrobe.*`, `material.*`, `variation.*` | `assemblyChoices`, `materialOverrides`, `poseVariation` |
| `clip.name`, `clip.start_sec` | An `object_clip` beat |
| `CutOrder` | `order` |
| 30 frames a second | `fps` of the scene. Set it to 30 |
| `cut.capture` with `cel` | `capture_still` with `set`, and its `.sample.json` |
| `cut.export`, `export_stop` | `render_sequence` with `record`, in parts with `from` and `to` |
| `animation.play_all` | `scene-cli film`, and a video of it |
| `files.list`, `files.clean`, `files.empty_trash` | `clean_files`, `empty_trash` |
| `post.set_preset`, `post.set_params` | `set_post_process`, or `postProcess` of a cut |
| `canonical.set_sheen` | `skin:sheen` in `material_overrides` |

[Il Teatrino's operators](il-teatrino-operators.md) has every command of the editor with its tool here.

A crossfade is a [`pose` beat](#changing-a-pose-inside-a-cut), for shared clips only. Layers and masks of an actor are not here. The editor's panels are not either. Its preview is not needed: `capture_still` shows any frame of any cut, and nothing in the scene changes.
