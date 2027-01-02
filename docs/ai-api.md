# MCP tools

All tools of `scene-cli mcp`. A test compares this page with the tools that the program lists. The names in arguments are `snake_case`, and those inside of scene JSON `camelCase`.

## Tools

| Tool | What it does |
| :--- | :--- |
| `list_assets` | List library glTF assets with `nodes`, selectable node names, transformed bounds, clip durations, `morphTargets`, attribution, poses, `material_slots`, `bone_tags` and memory footprint. Forward axis is unknown unless supplied by metadata; glTF itself does not standardize one. |
| `plan_rig` | Look at the rig of a file before an import: the 17 controls, hands, feet, face, tails, wings and places for equipment, with evidence, options and repair requests (`path`, `options`). Changes nothing. See [Parts of a rig](rig-modules.md). |
| `start_rig_repair` | Start a repair that `plan_rig` asks for (`path`, `plan_id`, `options`, `module`): copies the model and proposes options, changes for a repair program, or steps for a person. Runs nothing. See [Repair a rig](rig-repair.md). |
| `run_rig_repair` | Make approved `changes` in a job (`job_id`) with the program that the server was started with, and compare the result with the source. Returns `report`, `previews` and, if it passed, a `code`. |
| `finish_rig_repair` | `action` `import` registers the repaired model with that `code` (`id`, `name`, `attribution`), and `discard` stops and removes the job. |
| `import_asset` | Import a `.glb` / `.gltf` file (including Three.js `GLTFExporter` outputs) into the library and extract node hierarchy, transformed bounds, clip durations, `morphTargets`, armature relationships and materials. Optional `source_node` must be a unique named node; optional `attribution` is retained, and so are the `LICENSE*` and `LICENCE*` files next to a `.glb` that is copied into the store. A `.gltf`, or a `.glb` that needs files beside it, is used where it is: keep its licence files there. Poses, `rigProfile` and `resetToBindPose` are authored in `assets/library.json` (or via `UpsertPose`), not through this call. With `rig` (`plan_id`, `options`), a copy with the planned modules in its tag is imported. |
| `inspect_asset` | Supply exactly one of `asset_id` (library entry) or server-local `path`. Returns selectable node names and hierarchy, related meshes and armatures, transformed glTF POSITION `bounds`, `boundsPose` (`"bindPose"`), optional `bindPoseWarning` (`"bindPoseAppearsHorizontal"` when a clip-bearing asset's bind pose is much wider/deeper than tall), renderer-aligned per-node `groundingBounds`, height where POSITION accessor metadata exists, clip durations, `morphTargets` (`mesh.extras.targetNames`, fallback `target<index>`), forward-axis availability and attribution. An optional finite positive `target_height_m` adds `recommendedUnitScale` (`recommendedScaleTarget: "assetUnitScale"`) and `recommendedPlacementScale` (`recommendedUnitScale / unitScale` when `unitScale > 0`), leaving `unitScale` unchanged. Inspection matches rendered glTF scene 0; missing bounds and axis metadata are reported as unknown rather than guessed. |
| `inspect_model` | Report what a model file (`asset_id` or `path`) has and can do: `kind`, `verified` capabilities, `problems` with a way to fix each, and `text`, the same as from the `inspect` command of the [model tools](../crates/model-tools/README.md). `library` has the shared controls that an asset binds, and `package` the files beside a [generated body](../tools/generators/README.md): other qualities, garments, hair, props and skins. The files are found by their names, so give the `path` of the original. An import keeps a copy elsewhere. `full: true` adds the whole report. |
| `upsert_pose` | Create or edit a named pose of a library asset: `bone_overrides` (bone name, mapped through the asset's `rigProfile.bones`, to local Euler XYZ degrees; listed bones are set, others keep their value, `null` removes one), `root_offset`, `label`, `source_clip` (one of the asset's `clips`: that clip with the overrides layered on top) and `sample_time_sec` (freeze the clip; omitted: a new or replaced pose keeps playing, changing `source_clip` unfreezes an edited pose, any other edit keeps the current value). With a playing clip also `play_once` (stop at the end instead of a loop), `speed` (1 is that of the clip), `start_sec` (the second where it starts) and `keys` (changed moments, see [Keyframes](#keyframes)). `replace: true` starts from an empty pose (the label is kept); `root_offset` is in the root node's local space. A placement shows it through `pose_or_anim`. Validated for finite numbers, rig bone-map conflicts and `source_clip` membership (a bone whose node is missing from the model is skipped when rendering) and undoable. **Scene-local (T-065):** requires an active scene; the edit starts from the scene's pose of that id, else the library's, and is stored in the scene's `poseOverrides` (asset id → pose id → pose), where it shadows the library pose of the same id. It is saved with the scene: call `save_scene`. The library file and other library poses are never written. Returns `{ assetId, pose }`. |
| `upsert_assembly` | Create or replace the character assembly of a library asset in the active scene (T-069): `{ skeleton, slots: { slot: { variants: { id: component } } }, materials? }`. A component is `{ kind: "skin", sourceUri, provenance }` (a skinned glTF rebound onto the asset's skeleton; the rebind is refused when the inverse bind poses differ) or `{ kind: "node", node, provenance }` (a node of the asset's own glTF, shown or hidden). Every component needs `provenance { author, sourceUrl, version, license }`; the license must be in the active scene's allowlist. `sourceUri` is an absolute path here (in a library file a relative one resolves against the file). Each `skin` file must parse as a glTF (400 otherwise): an export copies it. A malformed assembly (missing required field) is 400. An incomplete provenance, an unlisted license (e.g. `PENDING-VERIFICATION`), an empty slot, or a replacement that removes a variant a placement has chosen is 422, and nothing changes. **Scene-local, like poses (T-065):** needs an active scene; the assembly is stored in the scene's `assemblyOverrides` (asset id → assembly), shadows the asset's library assembly, is saved with the scene (call `save_scene`) and is checked against that scene's allowlist again when the scene loads. The library file is never written; an assembly written into a library asset entry is the shared default. `export_scene` puts the effective assembly in the bundle's library (garment files copied, component provenance added to `ATTRIBUTION.md`). Undoable. Returns `{ assetId, assembly }`. |
| `set_assembly_choice` | Choose the variant a placement wears in an assembly slot (`slot`, `variant`). Unchosen slots inherit the character choice or fall back to the first variant. Choices belong to the placement: they are saved with the scene and exported with it, and two placements of one asset can differ. Unknown slots or variants are rejected with 422. Needs an active scene. Undoable. |
| `set_license_allowlist` | Replace the active scene's license allowlist for assembly components (`licenses`). Initial value when never set: `CC0-1.0`, `CC-BY-4.0`. It is saved with the scene next to the assemblies it governs, and a scene whose assemblies break its own list is rejected at load; a list that the scene's own assemblies (or the library assemblies of its placed assets) break is refused with 422, so a saved scene always reopens. A library file's assemblies need complete provenance but are not license-checked at import: the scene that uses them applies its own list when it loads. Undoable. |
| `pose_test_sheet` | Render a rig's axis test sheet (T-059). Supply `asset_id` and optional `bones` (canonical names; default every resolved joint), `angle_deg` (default 45, `0 < angle <= 180`), `width`/`height` per probe (default 360×480) and relative `out_dir` (default `pose-test-<asset_id>`). Each bone is rotated by −angle and +angle about local X, Y and Z through the `boneMap`, exactly as a pose would be, in one pbr render per probe of the asset alone (key light, 3/4 view framed on the rendered rest pose). The rows of `contact-sheet.html`/`.png` are `bone.axis` and the columns are `neg` \| `pos`. The active scene, library and undo history are unchanged. Returns `{ assetId, angleDeg, html, png, probes: [{ bone, axis, node, nodeAxes, neg, pos }] }`, where `nodeAxes` is where the canonical unit axis lands on the rig node. |
| `get_scene` | Return `scene` (the base manifest), `activeCutId`, `activeAnchor`, `activeCamera`, `renderPass`, `effectivePlacements` and `effectiveLights` for the selected anchor. |
| `get_scene_summary` | Return scene identity and render settings, active cut/anchor/camera, and counts for placements, groups, cuts and lights, without the manifest or effective placement list. |
| `inspect_scene` | Supply one or more of `placement_ids`, `group_ids`, `cut_ids`, `light_ids`. Returns only those records; placements include base and effective values for the selected cut anchor. Unknown requested IDs fail with 404. |
| `load_scene` | Load a scene from `path` (a file on this machine) or `scene` (inline JSON, as a file or as `get_scene` answers it). A scene from a path keeps its file for `save_scene` and `reload_scene`. Returns `sceneId`, `missingAssets`, `unresolvedDependencies` and `selectedCutId`. |
| `save_scene` | Write the scene to its file, as three.js JSON (see [Scene files](scene-files.md)). Nothing else writes it. `path` saves under a new name, which becomes the scene's file, and never replaces one. Refused if the file changed since it was loaded or saved. |
| `reload_scene` | Read the scene's file again, for example after a person edited it. Refused while there are unsaved edits, unless `discard: true`. Undo brings those back. |
| `export_scene` | Write the active scene, its used library entries, available glTFs (each with its `LICENSE*` and `LICENCE*` files; import a `.glb` again from its own folder if it was imported before the store kept them) and `ATTRIBUTION.md` into a new relative directory under the configured output root. Missing/unsafe model side files and external texture paths from asset material slots or placement overrides are listed as `unresolvedDependencies`; `#` colour values are not dependencies. This is separate from session save and does not change or save the active session. Existing export directories and paths outside the output root are rejected. |
| `add_placement` | Instantiate a library asset into the scene (`asset_id`, `transform`, `pose_or_anim`, `material_overrides`, optional `morph_weights` `{ name: weight }` synced onto base and rebound garment meshes, optional `pose_variation`; see [Seeded pose variation](#seeded-pose-variation)). |
| `snap_to_ground` | Adjust the placement so its lowest transformed glTF bound reaches world y=0. Compiled characters, profiled rigs and morphed placements use evaluated mesh bounds with cut overrides disabled. Static assets use the selected source node, unit scale, pivot, placement rotation/scale and group transform. One undoable transform update; reports an actionable error if bounds are unavailable and a `boundsWarning` when it must use stored node bounds because reinspection failed. |
| `update_placement` | Move/rotate/scale a placement, change its pose/clip timestamp, toggle visibility, override material slots (`#RRGGBB` replaces a slot's texture; see [FX sprites and slot colours](#fx-sprites-and-slot-colours)), replace `morph_weights` (`{}` clears them; omitted leaves them unchanged; applied to base and rebound garment meshes), or set `pose_variation` (`null` clears it; omitted leaves it unchanged). `face_clip` plays a face from another file; see [Face clips](#face-clips). `sockets`, `look_at` and `aim_at` attach props to joints and aim the head or a limb; see [Sockets and lookAt/aimAt](#sockets-and-lookataimat). All fields in one request apply together or not at all, as one undo step. |
| `edit_score` | Change the silent acting of one actor: keys, expressions, looks, gestures, angles of fingers and wrists, and picking up, holding, handing over and putting down a prop at a frame. See [Editing a score](acting.md#editing-a-score). One undo step for all `edits` of a call. |
| `inspect_score` | What the acting of an actor does at a frame, where its prop is, and what the model cannot play. Changes nothing. |
| `update_placements` | Body `{ "updates": [{ "id": ..., ... }] }` using the same typed fields as `update_placement`. Targets must be unique. The whole request is all or nothing and one undo step; an empty or invalid batch changes nothing. |
| `remove_placement` | Remove a placement from the scene. |
| `remove_placements` | Remove several placements (`ids`) at once: all or nothing, one undo step. |
| `list_groups` | The scene's groups with `transform`, `visible`, `poseVariation` and `members` (placement ids). |
| `upsert_group` | Create or update a group (`name`, `transform`, `visible`, `members`; a hidden group hides its members). A group is one level deep and holds placements; a member's own `transform` becomes local to the group, so moving the group moves it (cut-anchor overrides and `placement_path` beats are local too). `members` is the full member list; joining or leaving keeps the placement's world transform. `pose_variation` gives every member seeded joint offsets (`null` clears it; omitted keeps it). Atomic, one undo step. |
| `remove_group` | Delete a group. Body `{ "delete_members": true }` deletes its placements too; by default they are ungrouped and keep their world transform. |
| `list_actions` | The scene's shared actions (T-061): `{ actions: { id: [placement_path beats] }, warnings }`. Warnings are `actionMissing` (an `action_ref` naming a missing action; dormant) and `placementPathOverridesPosition` for shared paths, in each cut's local frames with `actionRefId` and `actionId`. |
| `upsert_action` | Body `{ "beats": [...] }`: create or replace an action, an ordered list of `placement_path` beats in the action's own source frames (example: `docs/schemas/shared-action.example.json`). A cut plays it with an `action_ref` beat `{ kind, id, startFrame, endFrame, actionId, sourceStartFrame? }` at source frame `sourceStartFrame + frame - startFrame` (default 0), in place in the cut's beat order, so a later active path wins. Scene FPS and path speeds are unchanged; cameras, shake, clip samples and duration stay per cut. An empty list, an empty id, a duplicate path id, a bad frame range, a nested `action_ref` or any other kind is 422 and changes nothing. Saved with the scene. MCP supplies `id`. Undoable. Returns the `list_actions` result. |
| `remove_action` | Remove an action. Its `action_ref` beats stay in their cuts, dormant, and are reported as `actionMissing` until the action returns. An unknown id is 422. Undoable. |
| `upsert_bone_tag` | Supply `asset_id` and a complete `tag` with `id`, `boneName`, `shape`, `colorHex`, `offset` and `scale`. Replaces the tag with that ID in memory. Returns `tagId`. Use `sphere`, `cube` or `box` for markers on placements with that tag active. |
| `clone_placement` | Copy the base placement 0.5 m along world X, preserving group membership, pose, tags and materials. MCP supplies `id`. Optional `new_id` defaults to the first available numbered suffix. Returns `placementId`. One undo step. `offset` `[x,y,z]` replaces the 0.5 m. `with_cuts: true` also copies what every cut says about it; see [Cuts and takes](cuts.md#order-copies-and-names). |
| `upsert_light` | Supply a complete `light` object with `id`, `kind` (point or directional), `pos`, `colorHex`, nonnegative `intensity` and optional `target`, `castShadow`. Returns `lightId`. |
| `remove_light` | Remove the scene light. References in cuts and beats remain dormant until the light returns. MCP supplies `id`. |
| `upsert_cut` | Supply a complete `cut` object with `id`, `name`, `order`, `durationFrames`, `deterministicSeed`, `start`, `end` and optional `beats`. Replaces both anchors and all beats. Returns `cutId` and `warnings`. |
| `list_cuts` | Return compact cut metadata sorted by `order`: override, beat and take counts, `labels`, `ticks` of the notes, `chosenTake`, `startsAtFrame` in the whole film and whether each cut is selected, with `frames` and `seconds` of the film. Optional `label` and `text` leave out others. |
| `inspect_cut` | Return the full authored cut and its warnings: placement-path conflicts, camera-follow warnings, and `animSampleIgnored` for an anchor `anim_time_sec` whose selection no longer plays a clip (for example after freezing the pose). Also `fingerprint` (for `change_cut`), `verticalFovDeg`, `ticks`, `takes` and `savedAs`, the take that has what the cut shows now. |
| `clone_cut` | Copy both anchors, beats and samples, preserving the source. Optional body `{ "new_id": ... }`; otherwise uses the first free `<id>_<number>`. Appends the copy to cut order; an existing requested ID returns 409. `behind: true` puts the copy right behind the first one. Labels are copied, notes and takes are not. |
| `patch_cut` | Sparse metadata patch for `name`, `order`, `duration_frames` and/or `deterministic_seed`. Unspecified fields, anchors and beats are preserved. An `order` already used by another cut returns 409. Use existing anchor tools for camera and placement edits. |
| `change_cut` | Change several settings of a cut (`id`: its id or unique name) at once: `changes` has the JSON form of a cut with only what changes, `null` takes a value from the scene again, and `expect` refuses if the cut is another one by now. One undo step. See [Cuts and takes](cuts.md). |
| `spread_cut` | Give settings of one cut to others. The first call lists every change with a code, and the call with `confirm` makes them. |
| `move_cut` | Change the place of a cut in the film: `to` (from 1) or `by`. |
| `label_cut`, `note_cut` | Add or remove labels; add, tick or remove one line in the notes. |
| `search_scenes` | Find cuts in all scene files below `dir`, without opening one. |
| `inspect_take`, `load_take`, `mark_take`, `compare_takes` | Read a take, go back to it, mark it as chosen or hidden, and compare two. See [Takes](cuts.md#takes). |
| `upsert_object_clip`, `remove_object_clip` | Keyed moves of objects for `object_clip` beats. See [Object clips](cuts.md#object-clips). |
| `export_otio` | The film as OpenTimelineIO for a video editor. See [For a video editor](cuts.md#for-a-video-editor). |
| `remove_cut` | Remove a cut with its anchors and beats. Clears the selection if active. MCP supplies `id`. Its takes go too; `photosKept` lists their files. |
| `undo` / `redo` | Step through shared edit history. Returns `changed`, false when the stack is empty. Undoing a session load detaches sync. |
| `set_render_pass` | Set `pass` to `pbr`, `cel`, `depth` or `mask` without moving the camera. Returns `renderPass`. |
| `set_camera` | Move the Photo-Mode camera (`pos`, `target`, `focal_length_mm`, `roll_deg`, `render_pass`). `vertical_fov_deg` can replace `focal_length_mm`. |
| `set_post_process` | Finish the pbr and cel pictures with depth of field, bloom, vignette and colour fringes, or not with `null`. See [Finish and sheen](cuts.md#finish-and-sheen). Undoable. |
| `switch_cut` | Select a cut’s `start` or `end` anchor, including static placement and light overrides. |
| `save_camera_to_cut` | Persist the current Photo-Mode camera into a Cut's `start` or `end` anchor. Returns `warnings` (`cameraFollowOverridesCamera` when a follow beat is active on that anchor). |
| `set_cut_override` | Set or clear how one placement looks at one anchor of a cut (`anchor`: `start` (default) \| `end`). Give `visible`, `transform` `{pos,rot,scale}`, `pose_or_anim`, `anim_time_sec`, `morph_weights`, `sockets`, `look_at` and/or `aim_at`; omitted fields keep their value. At an anchor, `sockets: []` and `look_at`/`aim_at: null` remove the base value (these switch at the cut midpoint like the pose), and `morph_weights: {}` clears base weights there (`morph_weights` interpolates linearly across the cut). A transform is replaced as a whole, so omitted `rot` and `scale` default to `[0,0,0]` and `[1,1,1]`. `anim_time_sec` is a finite absolute clip sample and requires a playing clip or unfrozen clip pose at that anchor. When either anchor has a sample, the clip time interpolates across the cut; an omitted anchor falls back to the base placement time (or zero). If neither anchor has a sample, existing base-time-plus-frame playback remains. A sample whose anchor selection does not play a clip, or on the end anchor of a one-frame cut, is ignored and reported as `animSampleIgnored`. `unset` lists fields to remove (`visible`, `transform`, `pose_or_anim`, `anim_time_sec`, `morph_weights`, `sockets`, `look_at`, `aim_at`) so they fall back to the base placement; a field cannot be both set and unset, and unsetting the last field removes the override. A sample is validated against the merged override, so unsetting a pose re-checks the remaining selection. An edit that leaves the override unchanged records no undo step. `clear: true` deletes the whole placement override at that anchor and ignores the other fields. MCP: cut id is `id`, plus `placement_id`. Undoable. Returns `{ cutId, anchor, placementId, override, warnings }` (`override` is null after a clear). `score`, `face_clip` and `pose_variation` (`null` for none here), `material_overrides` and `assembly_choices` (added to the placement's own by slot) work the same way. |
| `apply_cut_overrides` | Apply one edit to many placements at one anchor of a cut (`anchor`: `start` (default) \| `end`). Select with exactly one of `placement_ids` or `group_id` (every member). Give `translate` `[dx,dy,dz]`, `pose_or_anim` and/or `visible`. `translate` is a world-space offset added to each placement's position at that anchor (its override, else its base position) and stored group-local, so members keep their relative layout; rotation and scale are kept. Other override fields keep their value, and a changed `pose_or_anim` is checked against an existing `anim_time_sec` like `set_cut_override`. All overrides are one atomic `Batch`: one unknown placement or invalid override changes nothing (404/400), and one undo reverts the whole edit. An edit that changes nothing records no undo step. Base placements and other cuts are untouched. Repeated IDs are edited once. MCP: cut id is `id`. Returns `{ cutId, anchor, placementIds, overrides, warnings }`. |
| `face_placement` | Turn a placement's body to face exactly one of `point` `[x,y,z]` (world), `target_placement_id` (its position in the same scope) or `camera` `{cut_id, anchor \| frame}` (that evaluated frame's camera position). `scope` is required: `base` edits the placement's transform; `cut` edits its override at `cut_id`'s `anchor`, merging into the existing override (the base placement is untouched). Only world yaw changes; pitch, roll, position and scale stay as authored, in group-local space for grouped placements. The asset's `forwardAxis` is the facing axis; without one, local +Z is assumed and `forwardAxisFallback` is true. A target straight above or below, or a vertical forward axis, returns 400 without changes. MCP: placement id is `id`. Undoable. Returns `{ placementId, scope, transform, forwardAxis, forwardAxisFallback }`, plus `cutId`, `anchor` and path `warnings` in cut scope. |
| `frame_cut` | Solve and save a static camera for one anchor of a cut. See [Framing](#framing). MCP: cut id is `id`. Undoable. Returns `warnings` like `save_camera_to_cut`. |
| `list_beats` | A cut's timeline beats, its seed and length. A beat runs over `startFrame..=endFrame` of the cut on top of the start/end interpolation; outside that range it does nothing, so those frames match the cut without beats. |
| `upsert_beat` | Add or replace (same `id`) a beat, validated and undoable. Kinds: `light` (`lightId`, `intensity: [from,to]` and/or `colorHex: ["#rrggbb","#rrggbb"]`, ramped across the range), `camera_shake` (`amplitudeM`, `amplitudeRollDeg`, `frequencyHz`; smooth noise seeded by the cut's `deterministicSeed`, no wall clock), `placement_path` (`placementId`, `waypoints`, `speedMetersPerSec`; holds at the last waypoint). `particles` (`origin`, optional `ratePerSec` 30, `lifetimeSec` 1, `speedMetersPerSec` 1, `gravityMps2` 0, `sizeM` 0.05, `colorHex`; CPU-seeded camera-facing quads in the pbr pass and the pbr layer of cel (not mask or depth), none outside the frame range; example in `docs/schemas/particles-beat.example.json`). `action_ref` (`actionId`, optional `sourceStartFrame`; plays a shared action, see `upsert_action`). `camera_follow` (`placementId`, `offsetM` `[x,y,z]`, optional `lookOffsetM` (default zero) and `lookAtPlacementId` (default the followed placement); world-space metres; the camera sits at the placement's world position plus `offsetM` and aims at the look target plus `lookOffsetM`; lens and roll keep their interpolated values; example in `docs/schemas/camera-follow.example.json`). Any other kind is stored and written back untouched but not rendered. `object_clip` (`placementId`, `clipId`, `startSec`) plays a keyed move, see [Object clips](cuts.md#object-clips). `pose` (`placementId`, `poseOrAnim`, optional `startSec`, `fadeFrames` and `contacts`) shows another pose or clip, see [Changing a pose inside a cut](cuts.md#changing-a-pose-inside-a-cut). |
| `remove_beat` | Remove a beat by id. |
| `capture_photo` | Render the live camera using optional `width`, `height`, `pass` and `out_path`. Returns `{ path, width, height, pass, sha256 }` and an [MCP preview](#single-image-captures). `depth` writes a 16-bit grey PNG: value = 1 - distance/30 m (near white, far black, linear, distance along the view ray). `cel` is composed on the CPU from the pbr, depth and mask renders of the same frame: shadow pixels (luma < 0.30) are darkened to 60 %, and silhouettes and depth discontinuities get a dark outline. |
| `capture_still` | Evaluate a named `cut_id` at an `anchor` or zero-based `frame`. Accepts the same output settings as `capture_photo`. Optional `overlay: true` draws a centre crosshair, thirds grid and each placement's box and ID from the [frame report](#frame-report) of the same frame (off by default, which leaves the capture bytes unchanged; rejected for `depth`; filter with `overlay_placements` or `overlay_kinds`). Returns the photo metadata plus `cutId`, `frame`, `warnings` and an [MCP preview](#single-image-captures). `take: true` keeps everything the cut shows as a numbered [take](cuts.md#takes) with this photo. `set: true` writes four passes with a record, see [Sets](#sets-of-passes). |
| `frame_report` | Read-only report for `cut_id` at an `anchor` or zero-based `frame`, with optional `width` and `height`; selection and default size match `capture_still`. See [Frame report](#frame-report). |
| `export_contact_sheet` | Render each cut’s first and last evaluated frames in scene order. Optional `width`, `height` and `pass` default to scene dimensions and active pass. Relative `out_dir` defaults to `contact-sheet`. Returns `html`, `png` and `cutIds`. Keep the anchor PNGs alongside the HTML. Use unique filename-safe cut IDs, up to 300 cuts and a 256 MiB combined RGBA canvas. `from_takes: true` renders nothing and shows the photo of each cut's chosen take, or else its newest one, in the order of the film (default directory `take-sheet`). It returns `html`, `png`, `columns` and `tiles` (`tile`, `cutId`, `take`, `photo`), and no `cutIds`. |
| `render_sequence` | Render the frames of a cut, linearly interpolated between its start and end anchors (`cut_id`, `passes`, `from`/`to`, `width`, `height`, `out_dir`). Frame 0 is the start anchor, the last frame the end anchor; visibility and pose switch at the midpoint. At most 600 images per call; per-frame progress is written to the log. Returns `{ cutId, frames: [{ path, width, height, sha256 }] }`. CLI: `scene-cli sequence`, and `scene-cli film` for all cuts. A placement whose `pose_or_anim` names one of its asset's baked clips (`clips` in the library: the clip id is the glTF animation's name, an unnamed animation is `clip<N>`; the list may be partial or reordered, and a name the file does not have is a capture error) shows that clip at `anim_time_sec`. Time wraps modulo clip duration. Without cut-anchor samples, sequence time is `anim_time_sec + frame / fps`. If either anchor supplies `anim_time_sec`, its absolute sample interpolates to the other anchor (missing values fall back to the base time or zero), with no extra frame offset. `record: true` also writes `<cut_id>-<pass>.sequence.json`, which `export_otio` needs. |
| `clean_files` | Move pictures that nothing uses to `.trash` below the output directory. The first call lists them with a code, and the call with `confirm` moves them. See [Cleaning up](cuts.md#cleaning-up). |
| `empty_trash` | Delete what is in `.trash`, in the same two steps. |
| `get_resource_status` | Return live Linux telemetry (`ram_used_mb`, `ram_available_mb`, `psi_memory_avg10`, `psi_available`, `vram_used_mb`, `pressure_level`). `psi_available: false` means the PSI stall values are a constant 0, not "no pressure"; the ladder then runs on the RAM and VRAM ratios. `vram_source` is `drm`, `vulkan` or `null`. |

---

### Lighting and capture

Each anchor has a camera and optional `placements` and `lights` maps. To keep the key light warm throughout one shot, put the following field on both anchors of the cut sent to `upsert_cut`.

```json
{"lights": {"key": {"intensity": 1.0, "colorHex": "#ffd8b0"}}}
```

An omitted field inherits the scene light’s value. Remove the entry to clear both overrides. Sequence frames interpolate the anchor intensities and color channels before applying active light beats. In the [storyboard](schemas/storyboard.example.json), the key has intensity 2 in wide, 1 in close and 0.5 during frames 8–15 of close. The base light stays unchanged.

Output paths must be relative to the server output directory. Capture preflight rejects existing symbolic links below this directory. Keep that directory under server control during rendering.

### Seeded pose variation

`pose_variation` is `{ "seed": u64, "maxDeg": degrees in 0..=180, "joints": [canonical bone names] }` on a placement or a group (T-063). Each listed joint gets an independent signed offset in `-maxDeg..=maxDeg` on each local Euler axis. The offset is drawn from the seed, the layer (group or placement) and the **placement id**, so the same seed always gives the same result and reordering or adding crowd members leaves every existing member unchanged. A group's offsets (drawn per member id) and the placement's own add per axis. They are then added to the selected pose's bone rotation, or layered on a playing clip or the rest pose. Joints go through each asset's `rigProfile.bones`. A joint that a rig lacks is skipped. Variation never changes `anim_time_sec` or clip sample times. Both fields are optional and saved with the scene; manifests without them still load (`schemaVersion` stays 1).

### Seeking a placement and checking motion

To seek the base placement's current clip, send `{"id":"actor","anim_time_sec":0.25}` to `update_placement`. The selection stays unchanged. To switch clips and seek in one edit, also supply `pose_or_anim`. The stored value is a finite offset in seconds. Rendering wraps it modulo the clip duration, including negative offsets. An evaluated frame adds `frame / fps` before wrapping unless cut-anchor samples are present; sampled cut times interpolate as absolute times and are not advanced by another frame offset.

A named pose with a playing source clip also supports seeking. A frozen pose uses its own `sampleTimeSec`. A timestamp on a frozen, static, unknown or absent selection fails the entire patch. Choose a playable clip or change the frozen sample with `upsert_pose`. A cut's pose override still takes precedence over the base selection.

When evaluating a cut, Ragatta interpolates the anchor transforms, applies active path, light and particle beats in list order, then the last active `camera_follow` (on the group-composed world positions after the paths), then `camera_shake` on top, and finally composes the group transforms of the placements. Outside a follow's range the interpolated camera is kept; a follow that names a missing placement stays dormant, and a follow whose camera would sit on its target is rejected (same placement and offsets) or skipped for that frame (separate target). During its inclusive frame range a `placement_path` replaces the local position, even at zero speed. Rotation and scale still interpolate. The last active path for the same placement wins; an `action_ref` contributes its action's paths at its own position in the list, evaluated at the ref's source frame. Edit the waypoints to change the route. Shorten or remove the beat to restore the interpolated position.

`upsert_cut`, `list_beats`, `upsert_beat` and `remove_beat` report the cut's current conflicts in `warnings`. A transform edit through `set_cut_override` reports conflicts for that anchor. A `capture_still` warning applies to the requested frame. Look for `reason: "placementPathOverridesPosition"` with `cutId`, `placementId`, `beatId`, affected `anchors` and the path's `startFrame` and `endFrame` within the cut. These warnings leave the authored transforms and paths intact. Cut listings and beat edits also report `followPlacementMissing` (`beatId`, `placementIds`) for a dormant follow and `cameraFollowOverridesCamera` (`beatId`, `anchors`) for a follow active on an anchor frame; `frame_cut` and `save_camera_to_cut` return the latter for the anchor they edited, because the follow replaces that saved position and target when the cut is rendered.

### Single-image captures

Use `capture_photo` for the live Photo-Mode camera and selected anchor. Use `capture_still` to evaluate a cut from a snapshot with the same camera interpolation, placement overrides, clip time and beats as `render_sequence`. Neither action changes the selected cut, camera, session or undo history.

Both tools default to the scene dimensions and active render pass. Choose `pbr`, `cel`, `depth` or `mask` to override the pass for this image. The response uses the corresponding engine name (`PbrLit`, `CelOutline`, `Depth` or `SemanticMask`). The path, dimensions and SHA-256 always describe the full PNG saved under `--out-dir`.

`content[0]` is JSON text. By default `content[1]` is a base64 `image/png` preview scaled proportionally to at most 512 pixels on its longest edge. Smaller images keep their dimensions. Use `path_only: true` to skip PNG readback and receive the metadata alone. Sequences and contact sheets keep their existing file-based responses.

For `capture_still`, use a unique, filename-safe cut ID. Omit both selectors for the start frame. The `end` anchor resolves to the last frame, which is also frame 0 for a single-frame cut. Supplying both selectors, an invalid anchor or a frame outside the cut fails before rendering.

These MCP arguments work with the [storyboard fixture](schemas/storyboard.example.json) and `assets/test/test-library.json`.

```json
{"tool":"capture_still","arguments":{"cut_id":"close","frame":12,"width":960,"height":540,"pass":"pbr","out_path":"review/dim.png"}}
```

```json
{"tool":"capture_still","arguments":{"cut_id":"close","anchor":"end","path_only":true}}
```

Check `warnings` before treating a still as complete. Each dependency warning identifies the visible `placementId`, its `assetId`, the `reason` and the unresolved `value`. A missing library entry can appear as a placeholder and an unknown pose or clip can leave the figure in its default pose. Missing model files can prevent rendering. In that case the capture error carries the dependency warnings and MCP returns no image. Dependency checks exclude hidden placements, including members of hidden groups.

### Sets of passes

`capture_still` with `set: true` writes the pbr picture to `out_path` (by default a new name in `sets/`), and `.depth.png`, `.semantic.png` and `.cel.png` with that name before them. `<out_path>.sample.json` describes them:

- `cutId`, `frame`, `camera`, `width` and `height`
- `labels`: the colour of each placement in the semantic picture. Black is the background
- `files`: a checksum for the files of each model
- `pictures`: name, pass, checksum and length of each picture
- `sampleId`: the checksum of all of this

**Wait for the record.** It is written last, and is gone while pictures are replaced. After an interruption, the next capture with the same name brings the whole old set back first, or cleans up behind a new one that was complete.

Nothing is written if a model or a file that it needs is missing, if one of these files changes while the passes are drawn, or if the renderer fails. A set never replaces a file, unless `replace: true` and it is an earlier set. A picture of a take has a record too.

A picture waits for its models for 30 seconds, and as long for the renderer. Then the call fails, names the files that it waited for, and leaves the old picture. A model or texture that changed on the disk is read again.

### Frame report

`frame_report` renders the frame's semantic mask in memory (nothing is written, no scene state changes) and returns `{ cutId, frame, width, height, placements }` with one record per visible effective placement. Screen values are normalized viewport units, origin top-left; `bounds` is the placement's in-frame silhouette. Two visible placements whose IDs hash to the same mask colour fail the report with a 400 naming both; rename one.

| Field | Meaning |
|---|---|
| `visible`, `visibleFraction` | `visible` is true when any pixel survives occlusion. `visibleFraction` is surviving pixels over the placement's in-frame silhouette rendered alone: 0 fully hidden, 1 clear. |
| `screen`, `bounds`, `height` | Bounds centre `[u, v]`; `{left, top, right, bottom}`; bounds height as a fraction of the image. |
| `landmarks` | `head`, `neck`, `hand.L`, `hand.R`, `eye.L`, `eye.R`, each `{ world, screen }` from the evaluated pose. Pass `include_body_landmarks: true` to also read `upper_arm`, `forearm`, `thigh`, `shin` and `foot` with both `.L` and `.R` suffixes. The default report and the `frame_cut` target list stay unchanged. `screen` can lie outside 0..1. Rigs name nodes through the asset's `rigProfile.bones`; an unmapped canonical name is used as the node name. |
| `headTopMargin`, `headClipped`, `headTopSource` | The head top's normalized `v` (distance from the top edge); `headClipped` is true below `0.04` (S-013). The highest evaluated vertex attached to the head supplies `mesh`. The `bone` fallback adds the vertical head-to-neck distance to the head joint, or uses the head alone if the neck is unavailable. |
| `torsoHeightFraction` | Projected distance from the shoulder midpoint (`upper_arm.L/R`, else `chest`, else `neck`) to the hip midpoint (`thigh.L/R`, else `pelvis`, else `spine`) over image height. |
| `unavailable` | Reason for every `null` above: `noInFrameSilhouette`, `noSkeleton` (box, room or placeholder), `missingBone` or `behindCamera`. |

### Framing

`frame_cut` renders frame reports for a candidate camera, adjusts it and repeats, for up to four rounds. It stops early once every target is within 0.005 or one pixel, whichever is larger. It then saves the result to the destination anchor only, as one undoable `setCutCamera` diff. The live camera, placements, the other anchor and other cuts are unchanged.

| Input | Meaning |
|---|---|
| `anchor` | Anchor whose camera is replaced: `start` (default) or `end`. |
| `frame` | Zero-based frame whose evaluated state is framed. Requires an explicit `anchor`. Without it, the destination anchor's own frame is used. |
| `targets` | `[{placement_id, screen_u, screen_v, torso_height_frac?, landmark?}]`, in normalized screen units with the origin at the top left. The point placed is the placement's silhouette centre, or `landmark` (`head`, `neck`, `hand.L`, `hand.R`, `eye.L`, `eye.R`). `torso_height_frac` sets the camera distance through the report's `torsoHeightFraction`. |
| `margin` | Minimum gap between each target's silhouette and the image edges (default `0.05`, must be below `0.45`). When no target has a torso fraction, the camera dollies back until the targets fit. |
| `pov_placement_id` | Eye-level POV. The camera is placed at the midpoint of that placement's evaluated `eye.L` and `eye.R`, or at its `head` (`eyeSource: "head"`). Only the aim is solved. If the placement has neither, the call returns 400 and the cut is unchanged. |
| `width`, `height` | Report size; defaults to the scene's. |

Without a POV, the camera moves and keeps the destination anchor's view direction. Every mode keeps the focal length, sensor height and roll.

The top-of-head guard applies only when `headTopSource` is `mesh`, meaning the top of the head meshes as evaluated through the placement's pose and transforms. If that head is clipped, the solve pulls its top below the clip margin. This is a vertical-only constraint, so it does not move targets sideways. A `bone` head top is an unscaled estimate, so it is never used as a guard, and its `headClearance` is reported as `unverified`.

Unmet constraints do not fail the call. The camera from the last round is saved, and the problems are listed in `diagnostics`.

The call returns `{ cutId, anchor, frame, camera, report: {width, height, placements}, diagnostics }`. `diagnostics` holds:
- `eyeSource`: `eyes`, `head` or null;
- `residuals`: per target, the `want` and seen `screen` positions, the `error` and the torso fractions;
- `marginViolations`: `[{placementId, edges}]`;
- `headClearance`: per target, `ok`, `clipped`, `unverified` or `unavailable`;
- `rounds`.

A request fails without changes in these cases: a target is unknown or not visible at that frame, a requested landmark or torso is unavailable, or a value is out of range.

### Keyframes

`keys` of `upsert_pose` change moments of the clip that the pose plays. Joints get degrees on top of the clip, and face shapes go to a weight. This nods once in a slow walk, and is the file [pose-keys.example.json](schemas/pose-keys.example.json):

```json
{
  "id": "TEST-CESIUMMAN",
  "pose_id": "nod",
  "source_clip": "clip0",
  "play_once": true,
  "speed": 0.5,
  "start_sec": 0.2,
  "keys": [
    {"atSec": 0.5, "blendInSec": 0.25, "blendOutSec": 0.4, "joints": {"Skeleton_neck_joint_1": [20, 0, 0]}}
  ]
}
```

`at_sec` and the fades are seconds of the clip and not of the cut. Inside of `keys`, the names are those of the scene file, so `atSec`. The list replaces the one from before, and `[]` clears it. Give the pose to a placement with `"pose_or_anim": "nod"`.

### Face clips

A placement can play the face of one file on top of the body of another. Import both with `import_canonical_clip`, and name the face in `face_clip` of `update_placement` or `add_placement`:

```json
{"id": "ann", "pose_or_anim": "canonical:clip/walk", "face_clip": {"clip": "canonical:clip/talk", "timeSec": 0.0}}
```

`null` clears it. The scene file has it as `faceClip` of the placement. A clip that the scene does not have, or that has no `faceTracks`, is refused.

**A cut can have its own face, or none.** Give `faceClip` to `both` anchors with `change_cut`, or `face_clip` to each anchor with `set_cut_override`:

```json
{"id": "CUT-02", "changes": {"both": {"placements": {"ann": {"faceClip": {"clip": "canonical:clip/talk", "timeSec": 1.5}}}}}}
```

`"face_clip": null` in `set_cut_override` is no face at that anchor, while `null` in `change_cut` takes the face of the placement again. With only one anchor set, the face switches in the middle. Each cut starts at its `timeSec`, so a line goes on over a cut if the next one starts where the last one ended.

- **The names can differ.** A shape is stored by its channel, such as `JawOpen` for `jawOpen`, `AK_25_JawOpen` and `AU_26_JawDrop`. Other names play only on a shape of the same name. `capture_still` warns with `faceNotPlayed` about each track that the model has no shape for.
- **It has its own time.** `timeSec` is what a still shows, and a cut plays on from there. The clip loops if it was imported with `looping`.
- **Order:** the model's own clip, the face clip, `keys`, `morphWeights`, then the score. Keys are on the time of the body's clip.
- A clip with both plays its face only if `faceClip` names it. Joints in the file of a face, such as the head, the jaw and the eyes, do not play.

### Sockets and lookAt/aimAt

T-057 and T-062 are set with `update_placement` (base) or `set_cut_override` (one anchor):

```json
{ "id": "agent",
  "sockets": [{ "joint": "hand.R", "placementId": "gun", "offsetM": [0, 0.02, 0], "rotDeg": [0, 0, 0] }],
  "look_at": { "target": "neo:head", "joints": ["neck", "head"], "weight": 0.8 },
  "aim_at": { "joint": "upper_arm.R", "target": [1.0, 1.4, -3.0], "axis": "+Y" } }
```

- A socket stores the attached placement's id on the parent. Each frame, that placement's root follows the evaluated joint. `offsetM` is in metres along the joint's axes, `rotDeg` is applied after the joint's rotation, and the prop keeps its own scale. A placement has at most one socket parent.
- A target is a world point or `"placement:bone"`, evaluated at the rendered frame, so a moving bone is tracked. `lookAt` turns the evaluated head toward the target. Its gaze is the asset's `forwardAxis` (else +Z) as carried by the last joint from the rest pose, so a pose that already turned the head is corrected. The listed joints share the turn in order, the direction is re-solved from where the head ends up, and `weight` (0 keeps the pose, 1 looks straight at the target) scales it. `aimAt` points one bone's local `axis` at the target. It is one bone, not IK.
- Constraints apply after pose, pose variation and clip evaluation, then sockets follow the resulting joints. The body transform is unchanged, so `face_placement` still owns body facing.
- Joints are canonical names from the asset's `rigProfile.bones` (or recorded node names). Edits are rejected and change nothing for:
  - an unknown placement or joint
  - a self-target
  - a second socket parent
  - a dependency cycle, checked on the base scene and every cut anchor
  - removing a placement that something still references
- A degenerate target makes `capture_still` and `frame_report` fail with an error naming the placement, without changing the scene. Degenerate means a target at the joint's position, or an axis that cannot be turned.
- `frame_report` landmarks reflect the solved pose. Verify an attached prop against `landmarks["hand.R"].world`.

### FX sprites and slot colours

T-066 uses the library's `FX-SPRITE` (`builtin:sprite`), a unit quad centred on its pivot that faces the capture camera, roll included. Its placement `rotation` is ignored, and `scale` `[w, h, 1]` is its size in metres. Set the `color` slot to a PNG path for an alpha-blended texture, or to `#RRGGBB` for a flat colour. Mask and depth passes, and therefore `frame_report` and cel outlines, count only texels with alpha >= 0.5. A missing texture fails the capture. The next capture reloads it.

A sprite is an ordinary placement: undo, groups, cut `visible` overrides and sockets apply. Show a muzzle flash in one cut only by hiding it in the base and showing it at that cut's anchor:

```json
{ "tool": "add_placement", "args": { "id": "fx_1", "asset_id": "FX-SPRITE", "transform": { "pos": [0, 1.2, 0], "scale": [0.4, 0.4, 1] }, "material_overrides": { "color": "fx/muzzle.png" } } }
{ "tool": "update_placement", "args": { "id": "agent", "sockets": [{ "joint": "hand.R", "placementId": "fx_1", "offsetM": [0, 0.15, 0] }] } }
{ "tool": "update_placement", "args": { "id": "fx_1", "visible": false } }
{ "tool": "set_cut_override", "args": { "id": "shot_3", "placement_id": "fx_1", "visible": true } }
```

A socket places a sprite on the joint, and the camera still sets its orientation. Captures face the capture camera. The live viewport turns sprites to the orbit view every frame.

B-021: a `#RRGGBB` value on a glTF material slot that has a texture **replaces** the texture with that flat colour. It does not tint the texture. A file path sets the texture on a white base. Slots you do not edit keep their original materials.

### Recommended MCP blocking & VLM self-critique workflow

Use the blocking and framing tools here rather than external 2D/3D keypoint detectors for pose/camera math:

1. **Base pose:** Select a reusable semantic `NamedPose` (from the asset's library poses, `assets/poses/*.json`, or `upsert_pose` for scene-local adjustments; add `pose_variation` for crowds).
2. **Props & contacts:** Attach hand or body props via `sockets` so props track the evaluated joint automatically.
3. **Body direction:** Set root facing with `face_placement` (`point`, `target_placement_id`, or `camera`) instead of hand-computing yaw.
4. **Gaze & limb aim:** Direct head gaze with `look_at` and limb aim with `aim_at` in world space (`"placement:bone"` or `[x, y, z]`).
5. **Camera & distance math:** Solve camera position and framing with `frame_cut` (`targets` with `screen_u`/`screen_v`/`torso_height_frac`, `margin`, or `pov_placement_id`).
6. **Verify & iterate:** Inspect `frame_report` alongside `capture_still(overlay: true, overlay_placements: [...])` and refine via VLM visual self-critique.

## Example: place an actor and take a photo

```json
// 1. Agent places a rigged character from the library
{
  "tool": "add_placement",
  "arguments": {
    "id": "pl_hero_01",
    "asset_id": "CHAR-HERO",
    "transform": { "pos": [-2.6, 0.0, -1.6], "rot": [0.0, -0.35, 0.0], "scale": [1.0, 1.0, 1.0] },
    "pose_or_anim": "seated_chin_on_right_palm"
  }
}

// 2. Agent moves the Photo-Mode camera to an 85mm telephoto framing
{
  "tool": "set_camera",
  "arguments": {
    "pos": [-2.42, 1.24, 3.05],
    "target": [-2.6, 1.18, -1.6],
    "focal_length_mm": 85,
    "roll_deg": 0,
    "render_pass": "cel"
  }
}

// 3. Agent snaps a deterministic 1672x941 photo
{
  "tool": "capture_photo",
  "arguments": {
    "width": 1672,
    "height": 941,
    "out_path": "cut04-photo.png"
  }
}
```

### Canonical Rig & Motion (M-008)

| Tool | What it does |
|---|---|
| `generate_rig_profile` | Auto-generate canonical `RigProfile` from glTF rest pose and available joint mappings |
| `check_canonical_fk` | Independent FK direction check against canonical pose or clip |
| `upsert_canonical_pose` | Create/update reusable canonical pose (quaternion or S-013 Euler JSON) |
| `import_canonical_clip` | Import glTF animation into reusable canonical clip. Smooth (CUBICSPLINE) keys get more samples, so that the clip follows their curve. Weights of named face shapes become `faceTracks`, see [Face clips](#face-clips) |
| `rebake_character` | Proportion-rebake profiled character & skinned garments (`BlobStore` cached) |
| `fit_garments` | Dress a tagged humanoid with garment files: slot, variant and hidden regions from the tags, checked against the real joints |
| `set_placement_asset` | Switch a placement to another library asset (e.g. a rebaked character) |

## Character identities and v2 migration

Use `cargo run -p ragatta-cli -- upgrade --library old-library.json --scene old-scene.json --out-dir upgraded` with a fresh directory. The scene is optional. Keep the original files and source models for rollback. Older readers may reject v2 documents. A v2 library contains `schemaVersion`, `assets` and `characters`. A v1 asset array still loads. Supply the source rig during upgrade to resolve legacy names and Euler angles.

| Tool | Arguments |
| --- | --- |
| `list_characters` | none |
| `upsert_character` | `{"id":"guest","assetId":"TEST-CESIUMMAN"}` |
| `set_placement_character` | `{"id":"partner","character_id":"guest"}` |

Pass null for character_id to detach. Add a character to the library's characters array to share it across scenes. Upsert replaces the complete local definition in characterOverrides and shadows the same library ID. Definitions can include proportions, morphWeights and assemblyChoices. Use characterId alongside assetId in saved placements. Compiled geometry is derived on demand. Undo restores the previous binding or definition.

Named poses in v2 store XYZW quaternion deltas in `rotations` for canonical bones and `nodeRotations` for other nodes. The Euler authoring adapter still accepts `bone_overrides`. Upgraded poses keep the original XYZ angles in `eulerHints` for per-axis variation and compatibility responses while the angles still match the quaternion. Explicit `legacyMap` aliases and axis conventions take priority over inferred names. During upgrade, rig correction converts a local delta into the canonical rest frame. A missing source file can leave legacy mappings and angles unresolved. Restore the model and repeat the upgrade before removing v1 inputs.

Define vertex groups in the assembly, for example `"bodyRegions":{"chest":[{"mesh":0,"primitive":0,"vertices":[3,4,5]}]}`. Use `"hideRegions":["chest"]` on a skin or node variant. The selected variants contribute a union of hidden vertices per primitive. A triangle disappears when all three vertices belong to that union. Indices are zero-based and refer to the original body mesh. Strict session open checks the selected skin files before switching scenes.

A garment whose own tag has `hide_body_regions` hides the body meshes of those names (`body_torso` for `torso`) without any of this.

## Pose accuracy

For a placement that shows a shared pose or clip, `frame_report` has `poseAccuracy`: the largest angle between a bone and the shared pose (`maxErrorDeg`), the bone (`worstBone`), core bones that the model lacks, and whether it is within 1 degree. It is measured on the loaded joints, before keyframes, scores, `lookAt` and contacts. `check_canonical_fk` measures the same on the file.

## Silent acting

`update_placement` and `add_placement` take a `score`. See [Silent acting](acting.md). `frame_report` has `contacts` for a placement with contacts, or with a hand that a [grip](acting.md#grips) moves at that frame: how far each limb misses its target. The field is missing otherwise, and so is `gripProblems` without problems.
