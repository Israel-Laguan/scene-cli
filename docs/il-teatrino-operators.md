# From Il Teatrino's operators to these tools

Il Teatrino 1.1.1 has its commands as operators of the Jackdaw editor. This page says for each one what does the same here. A test checks that none of its operators is missing, and that every tool named here exists. All names start with `il_teatrino.` there.

**What is different for all of them**

- There is no active cut, no playhead and no selection. Name the cut, the frame and the placement. Without a cut, a change is for the scene.
- A change is one undo step. If any part of it is wrong, nothing changes, and the error says why.
- Inspecting returns JSON. No file is written for it.
- A capture is done when the tool returns. There is nothing to wait for, and nothing on screen that can change it on the way.

## Cuts and captures

| Operator | Here |
| --- | --- |
| `cut.create_from_camera`, `cut.record_start`, `cut.record_end`, `cut.record_key` | `upsert_cut`, then `save_camera_to_cut` for `start` or `end`. `frame_cut` finds a camera by what it shows |
| `cut.set_lens` | `change_cut` with `camera` and `zoom`. `upsert_beat` with `camera_follow` and `camera_shake` |
| `cut.set_light_key` | `change_cut` with `lights`, or `upsert_beat` with `light` |
| `cut.apply`, `cut.goto_start`, `cut.goto_mid`, `cut.goto_end` | Not needed: `capture_still` and `frame_report` take a `frame`. `switch_cut` shows an anchor in `get_scene` |
| `cut.get`, `cut.list` | `inspect_cut`, `list_cuts`, `search_scenes` |
| `cut.change`, `cut.spread`, `cut.move`, `cut.label`, `cut.note` | `change_cut`, `spread_cut`, `move_cut`, `label_cut`, `note_cut` |
| `cut.clone`, `cut.erase` | `clone_cut`, `remove_cut` |
| `cut.add_actor` | Not needed: every placement is in every cut. `change_cut` with `visible` leaves one out |
| `cut.capture` | `capture_still`, with `take` for a take and `set` for all passes |
| `cut.readiness` | Not needed: `capture_still` waits up to 30 seconds and says what it waited for |
| `cut.write_provenance` | The record that `capture_still` writes with `take` or `set` |
| `cut.export`, `cut.export_stop` | `render_sequence` with `record`. Use `from` and `to` for shorter calls. A call cannot be stopped |
| `cut.export_otio`, `cut.contact_sheet` | `export_otio`, `export_contact_sheet` with `from_takes` |
| `animation.play_all` | The command `scene-cli film` draws all cuts in their order, and `tools/rendering/encode.py` makes a video |
| `core.load_scene` | `load_scene` |
| `take.load`, `take.retake`, `take.choose`, `take.hide` | `load_take`, also with `from_scene`, and `mark_take` |
| `take.get`, `take.check`, `take.compare` | `inspect_take`, also with `check_files`, and `compare_takes` |
| `files.list`, `files.clean`, `files.empty_trash` | `clean_files`, `empty_trash`. Without `confirm` they list |
| `post.set_preset`, `post.set_params`, `post.off`, `post.portrait`, `post.cinematic`, `post.action`, `post.stylized` | `set_post_process`, or `postProcess` in `change_cut`. Motion blur is not supported |

## Acting

| Operator | Here |
| --- | --- |
| `performance.set_keyframe`, `face.set_channel`, `face.set_viseme`, `face.smile`, `face.blink` | `edit_score` with `key`. `face.blink` is the track `autoBlink` |
| `performance.remove_keyframe` | `edit_score` with `remove_key` |
| `performance.load`, `performance.export` | `update_placement` with `score`, `inspect_score` |
| `performance.copy` | `edit_score` with `copy_from` |
| `performance.reset` | `edit_score` with `reset`, also for one `region` |
| `face.set_expression`, `face.blend` | `edit_score` with `expressions` |
| `face.set` | `update_placement` with `morph_weights`. For limits, the actor needs a score with `faceLimits` |
| `face.inspect`, `hand.inspect`, `grip.inspect` | `inspect_score`, and `inspect_model` with `full` for the shapes and joints |
| `gaze.look`, `gaze.limits` | `edit_score` with `look` and `eye_limits` |
| `hand.gesture`, `hand.finger`, `hand.wrist` | `edit_score` with `gesture`, `bend_finger` and `bend_wrist` |
| `grip.add`, `grip.pick_up`, `grip.hold`, `grip.reposition`, `grip.release`, `grip.handoff` | `edit_score` with `add_prop`, `pick_up`, `hold`, `reposition`, `release` and `handoff` |
| `contact.inspect` | `frame_report` |
| `contact.set` | `change_cut` with `contacts`. A time window is `startFrame` and `endFrame` of a contact, in frames of the cut, and `fadeFrames` fades it ([how](cuts.md#contacts-for-a-part-of-a-cut)). `poleAt` is the place for an elbow or knee to point at, with or without a `target` for the hand or foot ([how](cuts.md#where-elbows-and-knees-point)) |

## Actors, clothes and poses

| Operator | Here |
| --- | --- |
| `character.add`, `character.duplicate` | `import_asset` and `add_placement`, `clone_placement` with `with_cuts` |
| `character.select` | Not needed |
| `pose.set_bone`, `pose.apply_preset`, `pose.preset_seated`, `pose.preset_wave`, `pose.reset` | `upsert_pose`, `update_placement` with `pose_or_anim` |
| `pose.set_variation` | `update_placement` with `pose_variation` |
| `animation.set`, `animation.travel` | `update_placement` with `pose_or_anim`, `anim_time_sec` and `transform`, or `change_cut` with `poseOrAnim`, `animTimeSec` and `transform` at both anchors. `upsert_pose` has the speed, the start and once. A [`pose` beat](cuts.md#changing-a-pose-inside-a-cut) fades between shared poses and clips |
| `animation.play`, `animation.pause` | Not needed: `render_sequence` draws every frame |
| `animation.layer`, `animation.upper_wave`, `animation.wave` | Not supported: layers. A `pose` beat fades from one shared clip to another. See [#3](https://github.com/Israel-Laguan/scene-cli/issues/3) |
| `canonical.apply_pose`, `canonical.apply_pose_json`, `canonical.play_clip`, `canonical.pose_aim`, `canonical.pose_idle`, `canonical.pose_seated`, `canonical.pose_tpose` | `upsert_canonical_pose` and `import_canonical_clip`, then `update_placement` with `canonical:pose/ID` or `canonical:clip/ID`. The poses are in `assets/poses` |
| `canonical.set_base_mesh`, `canonical.set_quality`, `canonical.quality_lowpoly`, `canonical.quality_midground`, `canonical.quality_highpoly`, `canonical.set_lod`, `canonical.lod_0`, `canonical.lod_1`, `canonical.lod_2`, `lod.set`, `lod.cinematic` | `inspect_model` lists the other files of a generated body. `import_asset` one, and `set_placement_asset` or an asset of its own in a placement. No level is chosen by distance |
| `canonical.set_slot`, `canonical.top_tunic`, `canonical.top_jacket`, `canonical.top_none`, `canonical.bottom_shorts`, `canonical.bottom_trousers`, `canonical.bottom_none` | `inspect_model` lists the garments, `fit_garments` checks and adds them, and `set_assembly_choice` or `assemblyChoices` of a cut picks one |
| `canonical.set_hands`, `canonical.hands_fingers`, `canonical.hands_ovoid`, `canonical.toggle_fingers` | `upsert_assembly` with a `node` for each pair of hands, and `set_assembly_choice` |
| `canonical.set_prop`, `canonical.prop_baton`, `canonical.prop_none` | `update_placement` with `sockets`. The places of the model's tag, such as `hand_r`, count too |
| `canonical.set_hair`, `canonical.set_hair_style`, `canonical.hstyle_afro`, `canonical.hstyle_bald`, `canonical.hstyle_curly`, `canonical.hstyle_ponytail`, `canonical.hstyle_semibald`, `canonical.hstyle_straight`, `canonical.hstyle_twintails`, `canonical.set_facial_hair`, `canonical.fhair_chin`, `canonical.fhair_goatee`, `canonical.fhair_mustache`, `canonical.fhair_none`, `canonical.fhair_stubble`, `canonical.set_nose_style`, `canonical.nose_aquiline`, `canonical.nose_button`, `canonical.nose_flat`, `canonical.nose_long`, `canonical.nose_none`, `canonical.nose_straight`, `canonical.nose_wide`, `canonical.set_eye_style`, `canonical.eye_almond`, `canonical.eye_anime`, `canonical.eye_bored`, `canonical.eye_comic`, `canonical.eye_round`, `canonical.eye_std`, `canonical.set_mouth_style`, `canonical.mouth_anime`, `canonical.mouth_comic`, `canonical.mouth_full`, `canonical.mouth_std`, `canonical.mouth_thin`, `canonical.set_face_fx`, `canonical.fx_toggle_blush`, `canonical.fx_toggle_sweat`, `canonical.fx_toggle_tears` | `inspect_model` lists the files under `accessories`. `import_asset` one, and hang it on `head_top` or `head` with `sockets`. Its styles are named by file |
| `canonical.set_proportions`, `canonical.set_weight`, `canonical.weight_avg`, `canonical.weight_heavy`, `canonical.weight_muscular`, `canonical.weight_slim`, `canonical.set_bust`, `canonical.bust_s`, `canonical.bust_m`, `canonical.bust_l`, `canonical.set_waist`, `canonical.waist_std`, `canonical.waist_cinch`, `canonical.set_face_shape`, `canonical.face_default`, `canonical.face_double_chin`, `canonical.face_pointy`, `canonical.face_round`, `canonical.face_square`, `canonical.face_wide`, `canonical.hair_bald`, `canonical.hair_short`, `canonical.hair_med`, `canonical.hair_long` | `update_placement` with `morph_weights`, or `upsert_character` for all placements of a character in this scene |
| `canonical.height_child`, `canonical.height_std`, `canonical.height_tall` | `update_placement` with a `scale` in `transform`, or `rebake_character` |
| `canonical.set_expression`, `canonical.expr_angry`, `canonical.expr_crying`, `canonical.expr_embarrassed`, `canonical.expr_happy`, `canonical.expr_neutral`, `canonical.expr_sad`, `canonical.expr_sleepy` | `update_placement` with `morph_weights` of the face parts, or `edit_score` for a model with channels |
| `canonical.set_colors`, `material.set_slot`, `canonical.set_skin_texture`, `canonical.skin_cyber`, `canonical.skin_dark`, `canonical.skin_default`, `canonical.skin_fair`, `canonical.skin_freckles`, `canonical.skin_tan`, `canonical.skin_tattoos` | `update_placement` with `material_overrides`: a colour or a texture for each slot. `inspect_model` lists the skins |
| `canonical.set_sheen`, `canonical.sheen_off`, `canonical.sheen_rim`, `canonical.sheen_sss`, `canonical.sheen_studio` | `update_placement` with `skin:sheen` in `material_overrides` |

## Models and measurements

| Operator | Here |
| --- | --- |
| `model.inspect`, `model.capabilities`, `model.validate` | `inspect_model`, with `full` for the whole report. The joints of a loaded actor: `frame_report` |
| `performance.sample`, `performance.memory` | Not supported: they measure the frames of an editor. `get_resource_status` has the memory of this program, and the log the time of each picture |

## Panels

The windows of the editor are not here: the acting window, the comparison of two takes, the list of cuts, the scrubber, the pose sliders and the list of takes. Each of their buttons calls one of the operators above. What only a window does is not supported: dragging a slider with a live view, typing in a note field, a photo as a thumbnail, and pausing actors that are out of view. A still or a frame has no such actors, because hidden placements are not loaded.
