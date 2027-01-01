# Migration audit

Does scene-cli have everything that is worth keeping from Il Teatrino and Ragatta? This is the state for tracker [#5](https://github.com/Israel-Laguan/scene-cli/issues/5) after the issues #14 to #30.

**In short:** all 218 records of the inventory have an outcome (110 ported, 51 already present, 26 replaced, 19 reference, 12 declined). Nothing in either old repository is waiting to be merged.

**Decided on 2027-01-01:** scene-cli is the main copy of the shared code. Ragatta is archived. Il Teatrino is not: it stays in maintenance as the extension for Jackdaw.

## Il Teatrino

Pinned at `6309cab`. Since then its `main` got two commits, #40 and #41, up to `62c298d`. They add the migration documents, one example, one comparison script and images, and change no behaviour. Four more, up to `cf1663b`, change only documents and the licence text. Thirteen branches look unmerged because their pull requests were squashed. Eleven have exactly the files of a commit on `main`, and merging the other two changes nothing.

### Records

| Record | What | Outcome | Pull request | Note |
| --- | --- | --- | --- | --- |
| BASE-001 | State changes and paths | Already present | before | In the first import of scene-cli |
| BASE-002 | Interchangeable parts and equipment choices | Already present | before | In the first import of scene-cli |
| BASE-003 | Cut beats | Already present | before | In the first import of scene-cli |
| BASE-004 | Humanoid v1, canonical poses and clips | Already present | before | In the first import of scene-cli |
| BASE-005 | Character proportions | Already present | before | In the first import of scene-cli |
| BASE-006 | Diff reconciliation | Already present | before | In the first import of scene-cli |
| BASE-007 | Grouped objects | Already present | before | In the first import of scene-cli |
| BASE-008 | Undo and history | Already present | before | In the first import of scene-cli |
| BASE-009 | crates/core/src lib | Already present | before | In the first import of scene-cli |
| BASE-010 | Lighting | Already present | before | In the first import of scene-cli |
| BASE-011 | Scene and asset serialization | Already present | before | In the first import of scene-cli |
| BASE-012 | Particles | Already present | before | In the first import of scene-cli |
| BASE-013 | Resource pressure policy | Already present | before | In the first import of scene-cli |
| BASE-014 | Pose and clip reconciliation | Already present | before | In the first import of scene-cli |
| BASE-015 | Sockets, aim, two-bone IK and contact constraints | Already present | before | In the first import of scene-cli |
| BASE-016 | Time and anchor sampling | Already present | before | In the first import of scene-cli |
| BASE-017 | Operation readiness | Already present | before | In the first import of scene-cli |
| BASE-018 | Model / Capability evidence | Already present | before | In the first import of scene-cli |
| BASE-019 | Model / Expression, blink and viseme vocabulary | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Moved to `ragatta-core`, for the acting in renderer and browser |
| BASE-020 | Model / Morph aliases | Already present | before | In the first import of scene-cli |
| BASE-021 | Model / Image metadata | Already present | before | In the first import of scene-cli |
| BASE-022 | Model / glTF inventory | Already present | before | In the first import of scene-cli |
| BASE-023 | crates/model/src lib | Already present | before | In the first import of scene-cli |
| BASE-024 | Model / Expression limits | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Moved to `ragatta-core`, for the acting in renderer and browser |
| BASE-025 | Model / Model inspection reports | Already present | before | In the first import of scene-cli |
| BASE-026 | Model / Model catalog | Already present | before | In the first import of scene-cli |
| BASE-027 | Model / Metadata tags | Already present | before | In the first import of scene-cli |
| BASE-028 | Model / URI handling | Already present | before | In the first import of scene-cli |
| BASE-029 | Sample cut states and split non-linear moves | Already present | before | In the first import of scene-cli |
| PALM-001 | Optional rig.palm_depth_m | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-001 | Eye and head tracking | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-002 | Src / Gesture | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-003 | Adaptive grip and skin contact | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-004 | Grasp / Pose | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-005 | Finger curl and opposition | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-006 | Palm placement | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-007 | Wrist rotation | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-008 | Two-hand carry and handoff | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-009 | Reach, hold and release windows | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| ACTING-010 | Prop collision geometry | Ported | [#31](https://github.com/Israel-Laguan/scene-cli/pull/31) |  |
| IMPORT-001 | Canonical T-pose controls | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-002 | Skeleton detection and joint aliases | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-003 | Canonicalize / Face | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-004 | tools/canonicalize main | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-005 | tools/canonicalize mod | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-006 | Animation retargeting | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-007 | Rest frames and inverse bind matrices | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-008 | Skin weights and vertex normalization | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-009 | Canonicalize / Rocketbox | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-010 | Canonicalize / Rocketbox Profile | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-011 | GLB and glTF inspection command | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-012 | Model / Array | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-013 | Model / Document | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-014 | Model / Files | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-015 | tools/model lib | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-016 | Model / Meshopt View | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-017 | Motion contact measurement | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| IMPORT-018 | Model / Scene | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-001 | Anatomical measurements and family detection | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-002 | Canonicalize / Import Cmu | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-003 | Canonicalize / Import Rocketbox | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-004 | Canonicalize / Import Rocketbox Motion | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-005 | Canonicalize / Retarget To Canonical V1 | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-006 | Canonicalize / Rocketbox Profile | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| MOTION-007 | Canonicalize / Sample Cmu | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-001 | Optimize / Clips | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-002 | Optimize / Compare | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-003 | Geometry simplification and protected detail | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-004 | tools/optimize main | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-005 | tools/optimize mod | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-006 | Optimize / Rocketbox Pack | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| OPTIMIZE-007 | Texture processing by role | Ported | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33) |  |
| WEB-001 | Bench / Job | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-002 | Bench / Page | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-003 | Bench / Run | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-004 | Bench / Typescript | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-005 | Bench / Wasm | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-006 | Src / Job | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-007 | browser/src main | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-008 | Src / Preview | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-009 | Src / Worker | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-010 | Src / Allocator | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-011 | browser/wasm/src lib | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| WEB-012 | Build browser and benchmark entry points | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-001 | Generators / Body Parts | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-002 | Generators / Face Parts | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-003 | Body archetypes and morph targets | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-004 | Clothing refitting | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-005 | Generators / Gen Highpoly V1 | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-006 | Midground LOD generation | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-007 | Generators / Hair Parts | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| BODIES-008 | Generators / Props | Ported | [#34](https://github.com/Israel-Laguan/scene-cli/pull/34) |  |
| ASSEMBLY-001 | Garment compatibility and rebinding | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | The slot from tags is ported |
| ASSEMBLY-002 | Body-region masking | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | By tag |
| ASSEMBLY-003 | Prop socket attachment | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | The sockets of the tag are ported |
| ASSEMBLY-004 | Body morph weights and proportions | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| ASSEMBLY-005 | Canonical / Diagnostics | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | `poseAccuracy` |
| ASSEMBLY-006 | Model switching and safe disposal of pending attachments | Replaced | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Every projection starts from an empty world |
| ASSEMBLY-007 | Canonical clip sampling and pose restoration | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| ASSEMBLY-008 | Canonical / Poses | Replaced | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Named and shared poses |
| ASSEMBLY-009 | Canonical / Presets | Replaced | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Files, tags and `inspect_model` |
| ASSEMBLY-010 | Src / Humanoid | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | The rig cache is replaced |
| ASSEMBLY-011 | Src / Model Report | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | `inspect_model` |
| ASSEMBLY-012 | Src / Morph Slots | Declined | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Two actors keep their own faces without it, as a test shows |
| SCORE-001 | Viseme interpolation and speech timing | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| SCORE-002 | Performance serialization and playback | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Editing with `edit_score` |
| SCORE-003 | Expression tracks and facial limits | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| SCORE-004 | Performance / Channels | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| SCORE-005 | Actor, camera and prop gaze targets | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| SCORE-006 | Performance / Gestures | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#36](https://github.com/Israel-Laguan/scene-cli/pull/36) | Fitted to the skin in #36 |
| SCORE-007 | Material slot overrides | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Tint of cutouts and opacity are ported |
| SCORE-008 | Performance / Region | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Editing with `edit_score` |
| SCORE-009 | Performance / Reliability | Ported | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) |  |
| SCORE-010 | Performance / Texture Replacement | Already present | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35) | Tint of cutouts and opacity are ported |
| CONTACT-001 | Reach limits, IK and contact constraints | Ported | [#36](https://github.com/Israel-Laguan/scene-cli/pull/36) | Without contact windows and elbow targets |
| CONTACT-002 | Src / Hands | Ported | [#36](https://github.com/Israel-Laguan/scene-cli/pull/36), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CONTACT-003 | Hands / Grip | Ported | [#36](https://github.com/Israel-Laguan/scene-cli/pull/36) |  |
| CONTACT-004 | Object pickup and release | Ported | [#36](https://github.com/Israel-Laguan/scene-cli/pull/36), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CONTACT-005 | Hands / Skin | Ported | [#36](https://github.com/Israel-Laguan/scene-cli/pull/36) |  |
| CONTACT-006 | Src / Rig | Already present | [#36](https://github.com/Israel-Laguan/scene-cli/pull/36) |  |
| STAGE-001 | Src / Asset Paths | Replaced | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) | Asset ids in a library |
| STAGE-002 | Src / Camera | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) | Lens, follow and shake were present |
| STAGE-003 | Src / Cast | Already present | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-004 | Src / Cuts | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-005 | Cuts / Change | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-006 | Cuts / Clips | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-007 | Cuts / Compare | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-008 | Cuts / Copy | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) | Cloning was present |
| STAGE-009 | Cuts / Files | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | `clean_files`, `empty_trash` |
| STAGE-010 | Cuts / Labels | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-011 | Cuts / Notes | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-012 | Cuts / Order | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Playing all cuts is `scene-cli film` |
| STAGE-013 | OpenTimelineIO interchange | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-014 | Cuts / Scenes | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) | For scene JSON. `.bsn` files are not read |
| STAGE-015 | Cuts / Sheet | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-016 | Cuts / Spread | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-017 | Cuts / State | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-018 | Cuts / Takes | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-019 | Src / Ragatta | Already present | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-020 | Src / Sequence | Ported | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-021 | Src / Stage | Replaced | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) | The projection of the runtime |
| STAGE-022 | Stage / Core Eval | Already present | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37) |  |
| STAGE-023 | Stage / Preview | Replaced | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Pictures start from the saved values |
| STAGE-024 | Stage / Suspend | Replaced | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Pictures start from the saved values |
| CAPTURE-001 | Rendering and capture readiness | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | As guarantees. The mechanism is another one |
| CAPTURE-002 | Capture / Cel | Already present | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-003 | Capture / Depth Pass | Already present | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-004 | Capture / Draw Order | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-005 | Overlapped frame export and timeout recovery | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | As guarantees. The mechanism is another one |
| CAPTURE-006 | Capture / Inputs | Replaced | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | A frozen copy of the scene |
| CAPTURE-007 | Capture / Publish | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-008 | Capture / Semantic Id Pass | Already present | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-009 | Src / Detail | Declined | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | No detail level is chosen by distance |
| CAPTURE-010 | Src / Metrics | Declined | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Measures an editor |
| CAPTURE-011 | Src / Post Process | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Without motion blur |
| CAPTURE-012 | Shaders / Mannequin Sheen | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-013 | Src / Sheen | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-014 | Rendering / Encode | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) |  |
| CAPTURE-015 | Rendering / Mannequin Sheets | Ported | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| CAPTURE-016 | Rendering / Render Archetypes Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-017 | Rendering / Render Canonical Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-018 | Rendering / Render Hair Face Lod Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-019 | Rendering / Render Highpoly Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-020 | Rendering / Render Highpoly Hands Toggle | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-021 | Rendering / Render Lod Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-022 | Rendering / Render Midground Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-023 | Rendering / Render Postprocess Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-024 | Rendering / Render Rocketbox | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-025 | Rendering / Render Sheen Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| CAPTURE-026 | Rendering / Render Suit Comparison | Reference | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Compares versions of models in the old editor |
| EDITOR-001 | MCP operator registration | Replaced | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | MCP tools |
| EDITOR-002 | Ui / Acting | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | `edit_score` and `inspect_score`, without a window |
| EDITOR-003 | Acting / Actions | Ported | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | `edit_score` and `inspect_score`, without a window |
| EDITOR-004 | Ui / Compare | Replaced | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Tools, without a window |
| EDITOR-005 | Ui / Cut Selector | Replaced | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Tools, without a window |
| EDITOR-006 | Ui / Frame Scrubber | Replaced | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | `frame` and `upsert_pose`, without dragging |
| EDITOR-007 | Ui / Kit | Declined | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Widgets of the editor |
| EDITOR-008 | src/ui mod | Declined | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Widgets of the editor |
| EDITOR-009 | Ui / Panel | Replaced | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Tools, without a window |
| EDITOR-010 | Ui / Pose Sliders | Replaced | [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | `frame` and `upsert_pose`, without dragging |
| EDITOR-011 | Ui / Takes | Replaced | [#37](https://github.com/Israel-Laguan/scene-cli/pull/37), [#38](https://github.com/Israel-Laguan/scene-cli/pull/38) | Tools, without a window |
| VERIFICATION-001 | Experiments / Rocketbox Draws | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Experiments |
| VERIFICATION-002 | Experiments / Rocketbox Evidence | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Experiments |
| VERIFICATION-003 | Experiments / Rocketbox Lab | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Experiments |
| VERIFICATION-004 | Experiments / Rocketbox Report | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Experiments |
| VERIFICATION-005 | Experiments / Silent Lab | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Experiments |
| VERIFICATION-006 | Tools / Paths | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Only serves the editor extension |
| VERIFICATION-007 | tools/release main | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Only serves the editor extension |
| VERIFICATION-008 | Verification / Acting | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-009 | Verification / Canonicalize | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-010 | Verification / Compressed | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-011 | Verification / Crowd | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | There is one renderer now |
| VERIFICATION-012 | Verification / Documents | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-013 | Verification / Exports | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-014 | Verification / Faces | Ported | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-015 | Verification / Fixtures | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-016 | Verification / Grip Solver | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Prototypes of the solver |
| VERIFICATION-017 | Verification / Hand Controls | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-018 | Verification / Hands | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-019 | Verification / Heads | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-020 | Verification / Lifecycle | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-021 | Verification / Matrix | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | There is one renderer now |
| VERIFICATION-022 | Verification / Matrix Scenes | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | There is one renderer now |
| VERIFICATION-023 | Verification / Mcp | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-024 | Verification / Models | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-025 | Verification / Motion | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-026 | Verification / Old Scores | Replaced | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#36](https://github.com/Israel-Laguan/scene-cli/pull/36), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `source_scores.rs`, `source_grips.rs`, `source_player.rs` |
| VERIFICATION-027 | Verification / Old Scores | Replaced | [#35](https://github.com/Israel-Laguan/scene-cli/pull/35), [#36](https://github.com/Israel-Laguan/scene-cli/pull/36), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `source_scores.rs`, `source_grips.rs`, `source_player.rs` |
| VERIFICATION-028 | Verification / Optimize | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-029 | Verification / Palm Grip | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Prototypes of the solver |
| VERIFICATION-030 | Verification / Rocketbox Verify | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-031 | Verification / Session | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Only serves the editor extension |
| VERIFICATION-032 | Verification / Silent Verify | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-033 | Verification / Support | Already present | [#33](https://github.com/Israel-Laguan/scene-cli/pull/33), [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |
| VERIFICATION-034 | Verification / Two Hands | Reference | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Prototypes of the solver |
| VERIFICATION-035 | Verification / Verify Canonical Mcp | Replaced | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | `replay` and tests, without the editor |
| VERIFICATION-036 | Verification / Walkthrough | Declined | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) | Only serves the editor extension |
| VERIFICATION-037 | Rendering / Demos | Ported | [#39](https://github.com/Israel-Laguan/scene-cli/pull/39) |  |

### Not here, on purpose

- The editor extension itself: windows, sliders, dragging, tutorials. [The operator page](il-teatrino-operators.md) says for all 218 operators which tool does the same, or that none does.
- `.bsn` scenes are not read. The ten demos were converted.
- Motion blur ([#49](https://github.com/Israel-Laguan/scene-cli/issues/49)), detail levels by distance ([#50](https://github.com/Israel-Laguan/scene-cli/issues/50)), contact windows ([#47](https://github.com/Israel-Laguan/scene-cli/issues/47)) and a place for an elbow to point at ([#48](https://github.com/Israel-Laguan/scene-cli/issues/48)). Each is now an issue of its own.
- Two clips at once in the renderer. Since this audit, shared clips can fade into each other ([#3](https://github.com/Israel-Laguan/scene-cli/issues/3)). The browser has clip layers.

## The ten demos

All ten scenes with their 12 scores are compared with the source's own player: every joint, weight and prop at 60 checkpoints. [Verification](verification.md#how-close-it-is) has every difference with its reason.

- **In CI,** one avatar and one clip of this repository stand in for all. The largest difference is 4.5 mm, at a straight elbow.
- **By hand,** with the avatars and clips of the source, because they are a download. The largest are 1.4 mm at a head and 0.032 of one face weight, both because of a rounding mistake in the source.

Pictures were compared by eye, because the source has no reference pictures in its repository.

## Ragatta

Looked at `f666b62`, read only. That is its last commit: the repository is archived. All its branches are in `main`; two look unmerged and have exactly the files of a commit there. scene-cli started from its core, bus, capture, runtime and MCP crates, and has all of its 70 MCP tools except five. **Only Ragatta has:**

| | Size | Recommendation |
| --- | --- | --- |
| Desktop app (`ragatta-app`) | 5,800 lines | Do not move. Ragatta itself stopped it in favour of an editor extension |
| REST API and MCP over HTTP | 370 lines | Do not move. MCP over stdio does the same. REST was dropped here before |
| Named sessions: `new_session`, `open_session`, `save_session`, `duplicate_session`, `list_sessions`, with autosave, a watch for changes by others and a check for conflicts | 1,000 lines | The only feature that some would miss. Here a scene is one file, saved with `save_scene`. Open an issue if you want autosave |
| `tools/sketchfab` downloader | 1 script | Keep a copy only if you still download from Sketchfab. It needs a token of yours |
| Spikes, plans and the tracker | documents | History. An archived repository stays readable |

## The tracker

| Item of [#5](https://github.com/Israel-Laguan/scene-cli/issues/5) | State |
| --- | --- |
| An outcome for every record, and Ragatta on its own | Proven, see the tables |
| A fresh checkout builds and runs alone, with import, save, restart, reload and capture over MCP and the commands | Proven, see [the end](#a-fresh-clone) |
| Ten demos and 12 scores, with a speaking character that gestures on its own and a moving one that holds a prop | Proven, see above. `crates/ragatta-runtime/tests/demos.rs` plays them |
| Models without a rig manifest work as before (v1) | Proven: they keep the 17 roles, see [Parts of a rig](rig-modules.md) |
| Parts of a rig survive a GLB round trip | Proven by tests, and with Blender 4.5.18 by hand |
| A failed or refused Blender repair changes nothing | Proven by tests with a stand-in program, and with Blender by hand |
| Three.js plays without Blender or a server | Proven by the browser suite, against samples of the native renderer |
| Limits of licensed assets, CMU, KTX2 and the live editor | Listed below |
| Source history, licences, credits and how to get assets | Proven, see below |
| Approval to archive | Decided: Ragatta is archived, and Il Teatrino stays in maintenance |

## Retirement checklist

| Gate | State |
| --- | --- |
| Commits since the pins, branches, and Ragatta on its own | Proven, see above |
| Local work that was never pushed | One computer checked: nothing of Il Teatrino. Of Ragatta, notes of its tracker and an early version of code that was merged later. **Needs you** for any other computer |
| An outcome for every record | Proven, see the table |
| Sign-off for what is left out | Given on 2027-01-01: the declined records, the editor, and what only Ragatta has |
| Licences, credits, generators and how to get assets | Proven: `NOTICE`, both licence texts, `tools/generators`, and [the import guide](../tools/import/README.md) with checksums. No download is in Git |
| Old scenes, saving and failed imports still work | Proven by the test suite, and by equal pictures before and after (#38) |
| Portable and browser suites | Proven in CI |
| Ten demos with licensed assets | Proven by hand for joints, weights and props. By eye for pictures |
| Checks on a graphics card | Proven by hand at `8e5ba80`: the 122 tests of `ragatta-runtime` pass on an Intel Arc of Lunar Lake with Mesa 26.1.4. The ten demos with avatars from a download were not run there. CI and the tests of the commands use software Vulkan |
| Comparison in the live editor | Not done, accepted as a limitation on 2027-01-01. Its player was compared without the editor window |
| CMU clips `02_01` and `10_01` | Not done, accepted as a limitation on 2027-01-01. The adapter is tested with made-up data, not with these clips |
| KTX2 textures | Kept by every tool, and drawn by the renderer. Making them smaller drops their largest levels and compresses nothing again. **Not shown** in the browser, and Blender cannot read them |
| Matrix lifecycle | Declined. It compared the editor with a second renderer, and there is one renderer now |
| Migration files stay available | Proven: issues link to commits. Archiving keeps those links |
| scene-cli is authoritative | Decided: yes. Il Teatrino gets only repairs and updates for Jackdaw |
| Approval to archive | Decided: Ragatta is archived, and Il Teatrino stays in maintenance |

## New work after the migration

| Issue | Pull request | Open |
| --- | --- | --- |
| #28 Parts of a rig, #9 smooth keys | [#40](https://github.com/Israel-Laguan/scene-cli/pull/40) | |
| #29 Repairs with Blender | [#41](https://github.com/Israel-Laguan/scene-cli/pull/41) | |
| #30 Layers in Three.js | [#41](https://github.com/Israel-Laguan/scene-cli/pull/41) | The three Rig Lab models of Sketchfab were [tried later](browser-acting.md#the-three-models-of-rig-lab). No old notes to compare with are known |

## A fresh clone

`main` at `9f474d5` was cloned into an empty folder, without either old repository beside it, on Linux with software Vulkan:

- It builds, and no `Cargo.toml` points outside the repository. The first build took about eight minutes on four cores.
- 725 tests pass. None fails, and no renderer test is skipped. Two are left out by default: a timing benchmark, and the ten demos with avatars from a download. The second was run as well, and passes with the differences above.
- Over MCP: import a Rocketbox avatar into an empty library, place it, take a picture, save, start again, and take it again. The two files are identical, and so is the one of the `photo` command.
- The ten demo scenes stay the same after edit and undo, and after save and restart.
