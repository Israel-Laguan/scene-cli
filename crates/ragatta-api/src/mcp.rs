//! MCP server (stdio). Tools: docs/ai-api.md.

use crate::service::*;
use base64::prelude::{BASE64_STANDARD, Engine as _};
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone)]
pub struct RagattaMcp {
    svc: Arc<Service>,
    #[allow(dead_code, reason = "read by the tool_handler macro")]
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct IdReq {
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdatePlacementTool {
    pub id: String,
    #[serde(flatten)]
    pub update: UpdatePlacementReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertGroupTool {
    pub id: String,
    #[serde(flatten)]
    pub group: UpsertGroupReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertActionTool {
    pub id: String,
    #[serde(flatten)]
    pub action: UpsertActionReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveGroupTool {
    pub id: String,
    #[serde(flatten)]
    pub remove: RemoveGroupReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CutTool {
    pub id: String,
    /// start (default) | end
    pub anchor: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CutCloneTool {
    pub id: String,
    #[serde(flatten)]
    pub clone: CloneCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CutPatchTool {
    pub id: String,
    #[serde(flatten)]
    pub patch: PatchCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChangeCutTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: ChangeCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SpreadCutTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: SpreadCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveCutTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: MoveCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LabelCutTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: LabelCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NoteCutTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: NoteCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct InspectTakeTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: InspectTakeReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LoadTakeTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: LoadTakeReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MarkTakeTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: MarkTakeReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CompareTakesTool {
    /// The cut's id, or a name that only one cut has.
    pub id: String,
    #[serde(flatten)]
    pub req: CompareTakesReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertObjectClipTool {
    /// The clip's id.
    pub id: String,
    #[serde(flatten)]
    pub req: UpsertObjectClipReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetCutOverrideTool {
    /// The cut's id.
    pub id: String,
    pub placement_id: String,
    #[serde(flatten)]
    pub set: SetCutOverrideReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CutBulkTool {
    /// The cut's id.
    pub id: String,
    #[serde(flatten)]
    pub bulk: BulkCutOverrideReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FrameCutTool {
    /// The cut's id.
    pub id: String,
    #[serde(flatten)]
    pub frame: FrameCutReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FacePlacementTool {
    /// The placement to turn.
    pub id: String,
    #[serde(flatten)]
    pub face: FacePlacementReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RebakeCharacterTool {
    pub id: String,
    #[serde(flatten)]
    pub req: RebakeCharacterReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetCharacterTool {
    pub id: String,
    #[serde(flatten)]
    pub req: SetCharacterReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPlacementAssetTool {
    pub id: String,
    #[serde(flatten)]
    pub req: SetPlacementAssetReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertCanonicalPoseTool {
    pub id: String,
    #[serde(flatten)]
    pub req: UpsertCanonicalPoseReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertPoseTool {
    /// The asset's id.
    pub id: String,
    /// The pose's id (a placement shows it through `pose_or_anim`).
    pub pose_id: String,
    #[serde(flatten)]
    pub pose: UpsertPoseReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertAssemblyTool {
    /// The library asset (the skeleton's rig) that gets the assembly.
    pub id: String,
    /// `{skeleton, slots:{slot:{variants:{id:{kind:"skin"|"node", sourceUri|node, provenance:{author,sourceUrl,version,license}}}}}, materials?}`.
    pub assembly: serde_json::Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FitGarmentsTool {
    /// The library asset of the body.
    pub id: String,
    #[serde(flatten)]
    pub fit: FitGarmentsReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetAssemblyChoiceTool {
    /// The placement.
    pub id: String,
    #[serde(flatten)]
    pub choice: SetAssemblyChoiceReq,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertBeatReq {
    pub cut_id: String,
    /// The beat object; see the tool description for the kinds.
    pub beat: serde_json::Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveBeatReq {
    pub cut_id: String,
    pub beat_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CaptureTool<T> {
    #[serde(flatten)]
    pub request: T,
    /// Skip reading the PNG and return only the full-resolution file metadata.
    #[serde(default)]
    pub path_only: bool,
}

fn out(r: ApiResult) -> Result<CallToolResult, ErrorData> {
    Ok(match r {
        Ok(v) => CallToolResult::success(vec![ContentBlock::text(v.to_string())]),
        // Tool-level errors are visible to the agent, including structured ResourceBlockReason JSON.
        Err(e) => CallToolResult::error(vec![ContentBlock::text(e.body.to_string())]),
    })
}

impl RagattaMcp {
    pub fn new(svc: Arc<Service>) -> Self {
        Self { svc, tool_router: Self::tool_router() }
    }

    async fn capture(&self, shot: Shot, path_only: bool) -> Result<CallToolResult, ErrorData> {
        let svc = self.svc.clone();
        let result =
            tokio::task::spawn_blocking(move || svc.capture_one(shot, !path_only)).await.map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        match result {
            Ok((metadata, png)) => {
                let mut content = vec![ContentBlock::text(metadata.to_string())];
                if let Some(png) = png {
                    content.push(ContentBlock::image(BASE64_STANDARD.encode(png), "image/png"));
                }
                Ok(CallToolResult::success(content))
            }
            Err(e) => out(Err(e)),
        }
    }

    async fn blocking(&self, f: impl FnOnce(&Service) -> ApiResult + Send + 'static) -> Result<CallToolResult, ErrorData> {
        let svc = self.svc.clone();
        let r = tokio::task::spawn_blocking(move || f(&svc)).await.map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        out(r)
    }
}

#[tool_router]
impl RagattaMcp {
    #[tool(
        description = "List library glTF assets with id, kind, poses, clips, morphTargets, material_slots, bone_tags, memory footprint and attribution (author, license, source_url) when the asset has one. Built-ins: builtin:box (a unit cube) and builtin:sprite (FX-SPRITE: a camera-facing unit quad for flashes and smoke; its color slot is a PNG path, alpha-blended, or a #RRGGBB colour)."
    )]
    async fn list_assets(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.list_assets())
    }

    #[tool(
        description = "Look at the rig of a server-local .glb/.gltf before an import: the 17 controls, hands, feet, face, eyes, jaw, tails, wings, more limbs and places for equipment, each with its evidence and what it offers. Returns planId for import_asset, options as checkboxes and sliders (controls), what stops it, and repair requests for what no option can fix. Changes nothing."
    )]
    async fn plan_rig(&self, Parameters(r): Parameters<PlanRigReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.plan_rig(r)).await
    }

    #[tool(
        description = "Start a repair that plan_rig asks for: copies the model into a job folder and says what would put the module right. That is options without any repair (options), changes for a repair program (changes), or steps for a person. Runs nothing. adapter says whether this server can run one."
    )]
    async fn start_rig_repair(&self, Parameters(r): Parameters<StartRepairReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.start_rig_repair(r)).await
    }

    #[tool(
        description = "Make approved changes ({op:'attach', joint, parent}) in a repair job with the program that this server was started with, such as Blender, and compare the result with the source: rest pose, clips, weights, materials, shapes, tag and every other module. Returns the report, preview pictures (before, after) and, if it passed, a code for finish_rig_repair. Registers nothing. Takes no program code."
    )]
    async fn run_rig_repair(&self, Parameters(r): Parameters<RunRepairReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.run_rig_repair(r)).await
    }

    #[tool(
        description = "End a repair job. action 'import' registers the repaired model with the code of the run whose report and previews were looked at (id, name, attribution as in import_asset). action 'discard' stops the program if it still runs and removes the job."
    )]
    async fn finish_rig_repair(&self, Parameters(r): Parameters<FinishRepairReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.finish_rig_repair(r)).await
    }

    #[tool(
        description = "Import a server-local .glb/.gltf (incl. Three.js GLTFExporter output) into the content-addressed library. It is remembered for later runs with the same blob directory. A model with files beside it (textures, buffers) is used where it is, so do not move it. With rig { plan_id: the planId of plan_rig, options: the same as there }, a derived copy is imported whose tag has the modules, after it was read again and compared with the source; the source is never changed."
    )]
    async fn import_asset(&self, Parameters(r): Parameters<ImportAssetReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.import_asset(r)).await
    }

    #[tool(
        description = "Inspect a library asset by asset_id or a server-local glTF by path. Optional positive target_height_m returns recommendedUnitScale (for asset unitScale), recommendedScaleTarget, and recommendedPlacementScale (null for unavailable height) without modifying the asset. Returns selectable nodes, mesh/armature relationships, transformed bounds, boundsPose, optional bindPoseWarning, per-node groundingBounds, height, clip durations, morphTargets, forward-axis availability and attribution."
    )]
    async fn inspect_asset(&self, Parameters(r): Parameters<InspectAssetReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.inspect_asset(r)).await
    }

    #[tool(
        description = "Report what a model file has and can do (asset_id or path): kind, verified capabilities, problems with a way to fix each, the same text as the `inspect` command, which of the 17 shared controls an asset binds, and for a generated body the files beside it: other qualities, garments, hair, props and skins. full=true adds every mesh, joint, shape and channel. Changes nothing."
    )]
    async fn inspect_model(&self, Parameters(r): Parameters<InspectModelReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.inspect_model(r)).await
    }

    #[tool(description = "Return the active SceneDoc, active cut, Photo-Mode camera, render pass and effective placements and lights.")]
    async fn get_scene(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.get_scene())
    }

    #[tool(
        description = "Return compact active-scene settings and counts without the manifest or effective placement list, plus `file`: its path, unsavedChanges and changedOnDisk."
    )]
    async fn get_scene_summary(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.get_scene_summary())
    }

    #[tool(
        description = "Inspect only requested placements, groups, cuts and/or lights by ID. Placements include authored and effective values for the selected cut anchor; provide at least one ID."
    )]
    async fn inspect_scene(&self, Parameters(r): Parameters<InspectSceneReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.inspect_scene(r))
    }

    #[tool(description = "Load a scene.json manifest (server-local `path` or inline `scene`) into the compositor.")]
    async fn load_scene(&self, Parameters(r): Parameters<LoadSceneReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.load_scene(r)).await
    }

    #[tool(
        description = "Export the active scene, its library entries, available glTF files and attribution to a new directory under the configured output root. Returns unresolved dependencies; does not save the active scene."
    )]
    async fn export_scene(&self, Parameters(r): Parameters<ExportSceneReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.export_scene(r)).await
    }

    #[tool(
        description = "Instantiate a library asset into the active scene (asset_id, transform, pose_or_anim, material_overrides, morph_weights?, pose_variation?, face_clip?, score?). morph_weights { name: weight } sets named (or target<index>) morph target weights on base and rebound garment meshes. pose_variation { seed, maxDeg, joints } adds seeded per-axis Euler offsets (degrees, canonical bone names) on top of the pose or clip, drawn from the seed and the placement id. A material_overrides #RRGGBB value replaces a textured slot's texture; a file path sets the texture. For a builtin:sprite set material_overrides.color to a PNG and scale [w,h,1] to its size in metres; it always faces the capture camera (its rotation is ignored). score { data, timeSec?, seed?, prop? } plays silent acting on top of the pose and its keys: `data` is a score document of version 1, 2 or 3 (expression, viseme and gaze tracks at 30 fps, visemes in seconds, gestures, look, grip), kept as written; `prop` is the id of the placement that its grip picks up, hands over and puts down; a cut plays it from timeSec, and a photo shows it at timeSec. face_clip { clip: 'canonical:clip/<id>', timeSec? } plays the face of a shared clip from import_canonical_clip beside whatever the body plays, on its own time. keys, morph_weights and the score come on top. capture_still warns with faceNotPlayed about tracks that the model has no shape for."
    )]
    async fn add_placement(&self, Parameters(r): Parameters<AddPlacementReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.add_placement(r))
    }

    #[tool(
        description = "Edit a base placement transform, pose, visibility, materials, morph_weights or pose_variation. morph_weights { name: weight } replaces the placement's morph target weights on base and rebound garment meshes ({} clears them; omitted leaves them unchanged). anim_time_sec alone seeks its current clip in seconds modulo duration. Static or frozen poses cannot be sought. pose_variation { seed, maxDeg (0..=180), joints (canonical bones) } sets seeded per-axis Euler offsets drawn from the seed and the placement id, added to its group's and layered on the pose or clip without changing clip time; null clears it. sockets [{ joint, placementId, offsetM?, rotDeg? }] attach other placements to this one's joints (canonical bone names, offsets in metres along the joint's axes; [] removes them). look_at { target: [x,y,z] | \"placement:bone\", joints? (default [neck, head]), weight? (0..=1) } turns the head chain toward the target; aim_at { joint, target, axis? (+X..-Z, default +Y) } points one bone's axis at it. Both apply after the pose, variation and clip and never move the body; null clears them. Unknown placements or joints, and dependency cycles, are rejected. A socketed builtin:sprite follows the joint but keeps facing the camera. A socket's joint can also be a place that the model's tag declares (hand_r, hand_l, head_top). score { data, timeSec?, seed?, prop? } plays silent acting on top of the pose and its keys: `data` is a score document of version 1, 2 or 3 (expression, viseme and gaze tracks at 30 fps, visemes in seconds, gestures, look, grip), kept as written; `prop` is the id of the placement that its grip picks up, hands over and puts down; a cut plays it from timeSec, and a photo shows it at timeSec; null clears it. capture_still warns with scoreNotPlayed about what a model cannot play. face_clip { clip: 'canonical:clip/<id>', timeSec? } plays the face of a shared clip from import_canonical_clip beside whatever the body plays, on its own time; null clears it. keys, morph_weights and the score come on top. capture_still warns with faceNotPlayed about tracks that the model has no shape for."
    )]
    async fn update_placement(&self, Parameters(r): Parameters<UpdatePlacementTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.update_placement(r.id, r.update))
    }

    #[tool(
        description = "Change the silent acting of one actor (placement_id) as one undo step, all edits or none. With cut_id, only what this cut shows. edits is a list of {op, ...}: key {channel, frame, weight}, remove_key {channel | 'look' | 'gestures.L' | 'gestures.R', frame}, expressions {mix: {happy: 0.6}, frame, ease?}, look {at, frame, head?, ease?, follow?}, eye_limits {inward?, outward?, up?, down?, converge?}, gesture {side: left|right|both, gesture, frame, weight?, ease?}, bend_finger {side, finger, base?, middle?, tip?, spread?, oppose?}, bend_wrist {side, flexion?, deviation?, twist?}, add_prop {prop}, pick_up {side, frame}, hold {side, frame, frames?, lift?}, reposition {frame, position, rotation?, frames?}, release {side, frame, frames?}, handoff {frame, overlap?, lift?}, reset {region?: face|eyes|left_hand|right_hand|grip}. Frames are those of the score, 30 a second, or with cut_frames=true those of the cut. pick_up, hold and handoff also take approach, strength and point; they need the renderer, because the prop is taken where that frame shows it. copy_from starts with the score of another actor. Returns the new score, and scoreNotPlayed for what the model lacks."
    )]
    async fn edit_score(&self, Parameters(r): Parameters<EditScoreReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.edit_score(r)).await
    }

    #[tool(
        description = "Read the silent acting of one actor (placement_id), as a cut shows it with cut_id, and what it does at a frame: tracks, speech, the look, for each hand its gesture, bends, hold and grip phase, and who carries the prop. With a prop, also where it is, how far each hand misses it, and grip problems. from says whether the cut or the scene has the score. Changes nothing."
    )]
    async fn inspect_score(&self, Parameters(r): Parameters<InspectScoreReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.inspect_score(r)).await
    }

    #[tool(
        description = "Apply typed updates to several placements in one atomic edit. `updates` contains objects with `id` and the same optional fields as update_placement. A failed update changes nothing; a successful call that changes anything is one undo step."
    )]
    async fn update_placements(&self, Parameters(r): Parameters<UpdatePlacementsReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.update_placements(r))
    }

    #[tool(
        description = "Move a placement vertically so the lowest point of its transformed glTF bounds touches y=0. Accounts for source-node bounds, unit scale, pivot, rotation, scale and group transform; one undoable edit."
    )]
    async fn snap_to_ground(&self, Parameters(r): Parameters<SnapToGroundReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.snap_to_ground(r)).await
    }

    #[tool(description = "Remove a placement from the active scene.")]
    async fn remove_placement(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_placement(r.id))
    }

    #[tool(description = "Remove several placements from the active scene at once (ids). All or nothing, one undo step.")]
    async fn remove_placements(&self, Parameters(r): Parameters<RemovePlacementsReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_placements(r))
    }

    #[tool(description = "List the active scene's groups with their transform and member placement ids.")]
    async fn list_groups(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.list_groups())
    }

    #[tool(
        description = "Create or update a group (id, name?, transform?, visible?, members?). A group is one level deep: it holds placements, whose own transform becomes local to it, so moving the group moves them. members is the full member list; joining and leaving keep each placement's world transform. A hidden group (visible=false) hides its members. pose_variation { seed, maxDeg, joints } gives every member seeded joint offsets drawn per member id and added to the member's own (null clears it; a joint a member's rig lacks is skipped). Atomic, one undo step."
    )]
    async fn upsert_group(&self, Parameters(r): Parameters<UpsertGroupTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_group(r.id, r.group))
    }

    #[tool(description = "Delete a group (id). delete_members=true deletes its placements too; otherwise they are ungrouped and keep their world transform.")]
    async fn remove_group(&self, Parameters(r): Parameters<RemoveGroupTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_group(r.id, r.remove))
    }

    #[tool(
        description = "List the active scene's shared actions (id -> ordered placement_path beats) with warnings: action_ref beats naming a missing action (actionMissing, dormant) and path conflicts of shared paths in each cut's local frames."
    )]
    async fn list_actions(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.list_actions())
    }

    #[tool(
        description = "Create or replace a shared action (id, beats). beats is an ordered list of placement_path beats in the action's own source frames; nested action_ref and other kinds are rejected. Cuts play it with an action_ref beat {kind:'action_ref',id,startFrame,endFrame,actionId,sourceStartFrame?} at source frame sourceStartFrame + frame - startFrame, in place in the cut's beat order (later active paths win); cameras, shake and timing stay per cut. Saved with the scene. Undoable."
    )]
    async fn upsert_action(&self, Parameters(r): Parameters<UpsertActionTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_action(r.id, r.action))
    }

    #[tool(description = "Remove a shared action (id). action_ref beats naming it stay in their cuts, dormant, and are reported as actionMissing. Undoable.")]
    async fn remove_action(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_action(r.id))
    }

    #[tool(description = "Move the Photo-Mode camera (pos, target, focal_length_mm 24-135 typical or vertical_fov_deg, roll_deg, render_pass).")]
    async fn set_camera(&self, Parameters(r): Parameters<SetCameraReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_camera(r))
    }

    #[tool(
        description = "Finish the pbr and cel pictures of the scene with depth of field, bloom, vignette, colour fringes and motion blur (pbr only), or not with null. post_process {preset? ('none' | 'portrait' | 'cinematic' | 'action' | 'stylized'), apertureFStops? (0 is off), focusM? (default: the camera's target), bloom?, vignette?, vignetteSmoothness?, chromaticAberration?, shutterDeg? (motion blur of a cut: 0 is off, 180 is usual in films, 360 is a whole frame), shutterSamples? (2 to 64, default 16; each takes as long as a picture)}: a value replaces that of the preset. change_cut with postProcess gives one cut its own. Undoable."
    )]
    async fn set_post_process(&self, Parameters(r): Parameters<SetPostProcessReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_post_process(r))
    }

    #[tool(description = "Jump to a Cut's start or end anchor (camera, placement and light overrides).")]
    async fn switch_cut(&self, Parameters(r): Parameters<CutTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.switch_cut(r.id, CutAnchorReq { anchor: r.anchor }))
    }

    #[tool(description = "Persist the current Photo-Mode camera into a Cut's start or end anchor.")]
    async fn save_camera_to_cut(&self, Parameters(r): Parameters<CutTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.save_camera_to_cut(r.id, CutAnchorReq { anchor: r.anchor }))
    }

    #[tool(
        description = "Set or clear how one placement looks at one anchor of a cut (id = cut id, placement_id, anchor = start (default) | end). Give visible, transform {pos,rot,scale}, pose_or_anim, morph_weights, face_clip, score, pose_variation, material_overrides and/or assembly_choices to set them (fields you omit keep their value; a transform is replaced as a whole, so an omitted rot is [0,0,0] and scale [1,1,1]), or clear=true to delete the placement's override at that anchor. The cut interpolates between its anchors (position, rotation, scale and morph_weights linearly; visibility and everything else switch at the midpoint, so set both anchors to change the whole cut). sockets, look_at, aim_at, face_clip, score and pose_variation take the update_placement shapes; material_overrides and assembly_choices add to the placement's own by slot; [] or null removes the base value at that anchor, {} clears morph_weights at that anchor, and unset falls back to the base. Check warnings for placement_path beats that replace the local position. visible toggles a builtin:sprite FX per cut. Undoable."
    )]
    async fn set_cut_override(&self, Parameters(r): Parameters<SetCutOverrideTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_cut_override(r.id, r.placement_id, r.set))
    }

    #[tool(
        description = "Apply one edit to many placements at one anchor of a cut, in one undoable step (id = cut id, anchor = start (default) | end). Select with placement_ids or group_id (exactly one). Give translate [dx,dy,dz] (world-space, added to each placement's position at that anchor; stored group-local), pose_or_anim and/or visible; other override fields keep their value. All or nothing: one bad placement changes nothing. Base placements and other cuts are untouched. Returns {cutId, anchor, placementIds, overrides, warnings}."
    )]
    async fn apply_cut_overrides(&self, Parameters(r): Parameters<CutBulkTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.apply_cut_overrides(r.id, r.bulk))
    }

    #[tool(
        description = "Turn a placement's body (world yaw only) to face a point [x,y,z], target_placement_id, or camera {cut_id, anchor|frame}. scope: base (edit the placement) | cut (edit its override at cut_id's anchor). Uses the asset's forwardAxis, else local +Z (forwardAxisFallback=true). Pitch, roll, position and scale stay as authored. A target straight above or below fails without changes. Undoable."
    )]
    async fn face_placement(&self, Parameters(r): Parameters<FacePlacementTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.face_placement(r.id, r.face))
    }

    #[tool(
        description = "Solve and save a static camera for one cut anchor (id = cut id, anchor = start (default) | end; frame selects the evaluated state and then needs anchor). targets: [{placement_id, screen_u, screen_v, torso_height_frac?, landmark?}] (normalized, origin top-left; default point is the silhouette centre). margin (default 0.05). pov_placement_id puts the camera at that character's eyes (else head; error if neither) and solves only the aim; otherwise the position is solved and the view direction kept. Lens and roll are kept. Saves the last round's camera even when constraints are unmet; see diagnostics {eyeSource, residuals, marginViolations, achievableMargins, conflicts, headClearance: ok|clipped|unverified (bone-estimated head top)|unavailable, rounds}. Undoable."
    )]
    async fn frame_cut(&self, Parameters(r): Parameters<FrameCutTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.frame_cut(r.id, r.frame)).await
    }

    #[tool(
        description = "List cuts in the order of the film with compact metadata, beat, override and take counts, labels, ticks of the notes, the first frame in the whole film and the selected-cut flag. Optional label (a whole one) and text (in id, name, notes or labels) leave out others."
    )]
    async fn list_cuts(&self, Parameters(r): Parameters<ListCutsReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.find_cuts(r))
    }

    #[tool(
        description = "Change several settings of one cut as one undo step; one wrong value changes nothing. changes has the JSON form of a cut with only what changes: {name?, durationFrames?, deterministicSeed?, zoom? ('focal' | 'angle': what stays even while the lens zooms), postProcess? (see set_post_process), notes?, labels?, beats?, start?, end?, both?}. An anchor (both stands for start and end) has camera {pos?, target?, rollDeg?, focalLengthMm? | verticalFovDeg?, sensorHeightMm?}, placements {id or unique name: {visible?, transform? (partial), poseOrAnim?, animTimeSec?, sockets?, lookAt?, aimAt?, contacts?, morphWeights?, faceClip?, score?, poseVariation?, materialOverrides?, assemblyChoices?}} and lights {id: {intensity?, colorHex?}}. null takes a value from the scene again (set_cut_override can say 'no lookAt here'). A contact {limb:'leftFoot'|'rightFoot'|'leftHand'|'rightHand',target?:[x,y,z]|'placement:bone',weight?,pole?,poleAt?,floorY?,startFrame?,endFrame?,fadeFrames?} with startFrame and endFrame (both inclusive) holds only in these frames of the cut, and fadeFrames fades it in and out inside them; give it in both, since anchors switch in the middle. Its elbow or knee bends to the world direction pole:[x,y,z], or points at the place poleAt:[x,y,z] in metres in the frame of the actor; without target, only the elbow or knee moves. expect is the fingerprint of inspect_cut, and the change is refused if the cut shows something else by now. Returns inspect_cut."
    )]
    async fn change_cut(&self, Parameters(r): Parameters<ChangeCutTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.change_cut(r.id, r.req)).await
    }

    #[tool(
        description = "Give settings of one cut (id) to others. settings names them: {cut: ['zoom'], camera: ['rollDeg'], placements: {actor: ['poseOrAnim','score']}, lights: {key: ['intensity']}}; start goes to start and end to end. to lists the other cuts (default: all). The first call changes nothing and returns every old and new value and a confirm code; the same call with confirm changes them all as one undo step. A setting that this cut has from the scene is cleared in the others. Takes stay as they are."
    )]
    async fn spread_cut(&self, Parameters(r): Parameters<SpreadCutTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.spread_cut(r.id, r.req)).await
    }

    #[tool(description = "Change the place of a cut in the film: to (from 1) or by (places later, below 0 for earlier). Returns list_cuts. Undoable.")]
    async fn move_cut(&self, Parameters(r): Parameters<MoveCutTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.move_cut(r.id, r.req))
    }

    #[tool(description = "Add or remove labels of a cut (ASCII letters, digits, _, - and .). list_cuts finds cuts by label. Undoable.")]
    async fn label_cut(&self, Parameters(r): Parameters<LabelCutTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.label_cut(r.id, r.req))
    }

    #[tool(
        description = "Change one line in the notes of a cut: add a line that can be ticked ('[ ] fix the hand @48', with frame for the number), tick a line by its number (again to open it), or remove one. Other lines stay as they are. Lines with a frame are markers in export_otio. Undoable."
    )]
    async fn note_cut(&self, Parameters(r): Parameters<NoteCutTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.note_cut(r.id, r.req))
    }

    #[tool(
        description = "Find cuts in all scene files below a server-local directory (dir) by label and/or text. Reads saved files only, and opens or changes none. problems names files that cannot be read."
    )]
    async fn search_scenes(&self, Parameters(r): Parameters<SearchScenesReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.search_scenes(r)).await
    }

    #[tool(
        description = "Read a take of a cut (take: its number, default the chosen or current one): the frozen cut, what the scene gave it, its photos, and problems, which says what changed in the scene since so that the take cannot bring it back. check_files also compares the photos and the files of the models. capture_still with take makes takes."
    )]
    async fn inspect_take(&self, Parameters(r): Parameters<InspectTakeTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.inspect_take(r.id, r.req)).await
    }

    #[tool(
        description = "Give a cut the settings of a take (default the chosen or current one) as one undo step. What the scene no longer gives is written into the cut, so other cuts stay as they are; loaded.problems says what a cut cannot set. keep=true first keeps the present settings as a take if none has them. from_scene=true starts from the values of the scene instead: camera, beats and who is in shot stay. Name, notes, labels and place of the cut stay."
    )]
    async fn load_take(&self, Parameters(r): Parameters<LoadTakeTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.load_take(r.id, r.req)).await
    }

    #[tool(
        description = "Mark a take (default the current one) as the good one with chosen, or leave it out of contact sheets with hidden. Its settings never change. Undoable."
    )]
    async fn mark_take(&self, Parameters(r): Parameters<MarkTakeTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.mark_take(r.id, r.req))
    }

    #[tool(
        description = "List every setting that differs between two takes of a cut (a: default the chosen one, b: default the current one), with their photos of the same frame if there are any. out_path also writes both photos side by side to a new relative .png file."
    )]
    async fn compare_takes(&self, Parameters(r): Parameters<CompareTakesTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.compare_takes(r.id, r.req)).await
    }

    #[tool(
        description = "Create or replace a keyed move of an object (id, clip {durationSec, speed? (default 1), repeat?, pos?, rot?, scale?}). A track is {interpolation? linear (default) | cubic | step, keys: [{atSec, value}]} with metres [x,y,z], a quaternion [x,y,z,w] or factors [x,y,z], in the space of the placement's group. A cut plays it with a beat {kind:'object_clip', id, startFrame, endFrame, placementId, clipId, startSec?}, and only what has keys is replaced. Saved with the scene. Undoable."
    )]
    async fn upsert_object_clip(&self, Parameters(r): Parameters<UpsertObjectClipTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_object_clip(r.id, r.req))
    }

    #[tool(
        description = "Remove an object clip (id). object_clip beats that name it stay in their cuts, dormant, and are reported as objectClipMissing. Undoable."
    )]
    async fn remove_object_clip(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_object_clip(r.id))
    }

    #[tool(
        description = "Write all cuts in the order of the film as OpenTimelineIO for a video editor (out_path: a new relative .otio file; pass). Each clip points to the newest sequence that render_sequence recorded with record=true, if it shows the cut as it is now with unchanged models and pictures. sequence_dirs names directories other than sequence-<cut_id>. withoutFrames says why a cut has none."
    )]
    async fn export_otio(&self, Parameters(r): Parameters<ExportOtioReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.export_otio(r)).await
    }

    #[tool(
        description = "Inspect one cut by id. Returns its complete authored definition, fingerprint (for change_cut), verticalFovDeg, ticks, takes, savedAs (the take that has what it shows now) and warnings: placement-path conflicts, dormant beats and `animSampleIgnored` for anchor clip samples that have no effect."
    )]
    async fn inspect_cut(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.inspect_cut(&r.id))
    }

    #[tool(
        description = "Clone a complete cut, including both anchors, beats and placement samples. Optional `new_id`; otherwise uses the first free `<id>_<number>`. The clone is appended to cut order, or stands right behind the first with behind=true. Labels are copied; notes and takes stay with the first."
    )]
    async fn clone_cut(&self, Parameters(r): Parameters<CutCloneTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.clone_cut(r.id, r.clone))
    }

    #[tool(
        description = "Patch cut metadata only: `name`, `order`, `duration_frames`, and/or `deterministic_seed`. Unspecified fields, anchors and beats stay unchanged. Use the anchor-specific camera and placement tools for anchor edits."
    )]
    async fn patch_cut(&self, Parameters(r): Parameters<CutPatchTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.patch_cut(r.id, r.patch))
    }

    #[tool(
        description = "Create or edit a named pose of a library asset (id = asset id, pose_id, label?, bone_overrides?, root_offset?, source_clip?, sample_time_sec?, play_once?, speed?, start_sec?, keys?, replace?). bone_overrides maps a bone name (through the asset's boneMap) to local Euler XYZ degrees [x,y,z]: listed bones are set, others keep their value, null removes one. source_clip names one of the asset's clips, or `canonical:clip/<id>` for a shared clip from import_canonical_clip: the pose is that clip with the overrides layered on top; add sample_time_sec to freeze it. Omitted, a new or replaced pose keeps playing, changing source_clip unfreezes an edited pose, and any other edit keeps the current value. keys changes moments of the clip without editing it: each has atSec (clip time), blendInSec, blendOutSec, joints {bone: [x,y,z] degrees added} and face {shape: weight}; the list replaces the current one and [] clears it. inspect_asset lists clips, lengths and face shapes. replace=true starts from an empty pose (the label is kept). root_offset is in the root node's local space. A placement shows the pose through pose_or_anim. The edit is a scene-local pose in the active scene (poseOverrides): it starts from the scene's pose of that id, else the library's, shadows the library pose, is saved with the scene and is never written to the library file. Validated against the rig and undoable; needs an active scene."
    )]
    async fn upsert_pose(&self, Parameters(r): Parameters<UpsertPoseTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_pose(r.id, r.pose_id, r.pose))
    }

    #[tool(description = "Auto-generate a canonical RigProfile for a library asset from its glTF rest pose and boneMap (T-091). Undoable.")]
    async fn generate_rig_profile(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.generate_rig_profile(r.id)).await
    }

    #[tool(description = "Run independent FK verification on a profiled asset against a canonical pose or clip (T-091).")]
    async fn check_canonical_fk(&self, Parameters(r): Parameters<CheckCanonicalFkReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.check_canonical_fk(r)).await
    }

    #[tool(
        description = "Create or replace a reusable canonical pose in the active scene, from quaternion rotations or S-013 Euler JSON (T-090/T-092). Undoable."
    )]
    async fn upsert_canonical_pose(&self, Parameters(r): Parameters<UpsertCanonicalPoseTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_canonical_pose(r.id, r.req))
    }

    #[tool(
        description = "Import a glTF animation into a reusable canonical clip in the active scene (T-092). Weights of named face shapes are kept as faceTracks, which face_clip of update_placement and set_cut_override plays. Undoable."
    )]
    async fn import_canonical_clip(&self, Parameters(r): Parameters<ImportCanonicalClipReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.import_canonical_clip(r)).await
    }

    #[tool(description = "Rebake a profiled character and its skinned garments to new height/arms/legs proportions (T-093).")]
    async fn rebake_character(&self, Parameters(r): Parameters<RebakeCharacterTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.rebake_character(r.id, r.req)).await
    }

    #[tool(description = "List reusable characters with active scene edits applied.")]
    async fn list_characters(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.list_characters())
    }

    #[tool(description = "Create or replace a scene-local character definition shadowing the library identity. Undoable.")]
    async fn upsert_character(&self, Parameters(r): Parameters<ragatta_core::CharacterDef>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.upsert_character(r)).await
    }

    #[tool(description = "Assign a reusable character to a placement, or detach with null. Undoable.")]
    async fn set_placement_character(&self, Parameters(r): Parameters<SetCharacterTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.set_placement_character(r.id, r.req)).await
    }

    #[tool(description = "Switch a placement to another library asset (e.g. a rebaked character) (T-093). Undoable.")]
    async fn set_placement_asset(&self, Parameters(r): Parameters<SetPlacementAssetTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_placement_asset(r.id, r.req))
    }

    #[tool(
        description = "Create or replace the character assembly of a library asset in the active scene (id, assembly). Scene-local like upsert_pose: it shadows the library assembly, is saved with the scene and is never written to the library file. An assembly is {skeleton, slots:{slot:{variants:{variantId:component}}}, materials?:{slot:{variantId:'#RRGGBB'|texture}}}; a component is {kind:'skin', sourceUri, provenance} (a skinned glTF rebound onto the asset's skeleton) or {kind:'node', node, provenance} (a node of the asset's own glTF shown or hidden). Every component needs provenance {author, sourceUrl, version, license}; the license must be in the active scene's allowlist (default CC0-1.0, CC-BY-4.0; see set_license_allowlist). Nothing is changed when validation fails. Undoable."
    )]
    async fn upsert_assembly(&self, Parameters(r): Parameters<UpsertAssemblyTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_assembly(r.id, r.assembly))
    }

    #[tool(
        description = "Dress a tagged humanoid with garment files made for it (id = library asset id, garments: [path], provenance {author, sourceUrl, version, license}). The tags of the files name the slot, the variant and the body regions that the garment hides; the real joints and inverse binds of both files decide whether it fits. Adds to the asset's assembly in the active scene, as upsert_assembly does. The first variant of a slot is worn until set_assembly_choice picks another. One garment that does not fit changes nothing. Undoable."
    )]
    async fn fit_garments(&self, Parameters(r): Parameters<FitGarmentsTool>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.fit_garments(r.id, r.fit)).await
    }

    #[tool(
        description = "Choose the variant a placement wears in an assembly slot (id = placement id, slot, variant). Slots and variants come from the placement's asset assembly; unchosen slots wear their first variant. Each placement keeps its own choices, saved with the scene and exported with the scene. Needs an active scene. Undoable."
    )]
    async fn set_assembly_choice(&self, Parameters(r): Parameters<SetAssemblyChoiceTool>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_assembly_choice(r.id, r.choice))
    }

    #[tool(
        description = "Replace the active scene's licence allowlist for assembly components (licenses: [string]). Default when never set: CC0-1.0 and CC-BY-4.0. Applies to later upsert_assembly calls; existing assemblies are not re-checked. Needs an active scene. Undoable."
    )]
    async fn set_license_allowlist(&self, Parameters(r): Parameters<SetLicenseAllowlistReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_license_allowlist(r))
    }

    #[tool(
        description = "Save the active scene to its file (atomic). Refused when the file changed on disk after it was loaded: reload it, or pass a new `path`. A `path` that exists is never replaced. Nothing is saved automatically."
    )]
    async fn save_scene(&self, Parameters(r): Parameters<SaveSceneReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.save_scene(r)).await
    }

    #[tool(description = "Read the scene file again after a person edited it. Refused while there are unsaved edits, unless discard=true. One undoable step.")]
    async fn reload_scene(&self, Parameters(r): Parameters<ReloadSceneReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.reload_scene(r)).await
    }

    #[tool(
        description = "List a cut's timeline beats. Beats run over startFrame..=endFrame of the cut, on top of the start/end interpolation (id). Includes path conflict and camera_follow warnings."
    )]
    async fn list_beats(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.list_beats(&r.id))
    }

    #[tool(
        description = "Add or replace (same id) a beat on a cut. beat is one of {kind:'light',id,startFrame,endFrame,lightId,intensity:[from,to]?,colorHex:['#rrggbb','#rrggbb']?}, {kind:'camera_shake',id,startFrame,endFrame,amplitudeM,amplitudeRollDeg?,frequencyHz} (noise is seeded by the cut's deterministicSeed), {kind:'placement_path',id,startFrame,endFrame,placementId,waypoints:[[x,y,z],...],speedMetersPerSec} (replaces local position, holds at the last waypoint, warns on anchor conflicts), {kind:'particles',id,startFrame,endFrame,origin:[x,y,z],ratePerSec?,lifetimeSec?,speedMetersPerSec?,gravityMps2?,sizeM?,colorHex?} (seeded burst of camera-facing quads in the pbr pass, none outside the frame range; ratePerSec*lifetimeSec at most 5000 per beat, and all beats together show at most 5000 particles per frame, cut in list order, so a later overlapping beat can lose its particles), {kind:'action_ref',id,startFrame,endFrame,actionId,sourceStartFrame?} (plays a shared action, see upsert_action; dormant with an actionMissing warning while the action is missing), {kind:'camera_follow',id,startFrame,endFrame,placementId,offsetM:[x,y,z],lookOffsetM?:[x,y,z],lookAtPlacementId?} (camera at the placement's world position + offsetM, aimed at lookAtPlacementId, default the same placement, + lookOffsetM; applied after paths and group transforms, before shake; lens and roll stay interpolated; the last active follow wins; a missing placement leaves it dormant with a warning, and one active on an anchor frame warns that it replaces that anchor's camera). {kind:'object_clip',id,startFrame,endFrame,placementId,clipId,startSec?} (plays a keyed clip, see upsert_object_clip; dormant with an objectClipMissing warning while the clip or placement is missing), {kind:'pose',id,startFrame,endFrame,placementId,poseOrAnim,startSec?,fadeFrames?,contacts?} (shows another pose or clip in these frames; fadeFrames fades it in from what was shown, which keeps playing, and works only between shared canonical:pose/… and canonical:clip/… without keys or overrides; contacts [{limb:'leftFoot'|'rightFoot'|'leftHand'|'rightHand',target?:[x,y,z]|'placement:bone',weight?,pole?,poleAt?,floorY?,startFrame?,endFrame?,fadeFrames?}] replace the placement's own in these frames). Other kinds are stored but not rendered. Undoable."
    )]
    async fn upsert_beat(&self, Parameters(r): Parameters<UpsertBeatReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_beat(r.cut_id, r.beat))
    }

    #[tool(description = "Remove a beat from a cut by id (cut_id, beat_id). Undoable.")]
    async fn remove_beat(&self, Parameters(r): Parameters<RemoveBeatReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_beat(r.cut_id, r.beat_id))
    }

    #[tool(description = "Add or replace a complete scene light by id (directional or point).")]
    async fn upsert_light(&self, Parameters(r): Parameters<UpsertLightReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_light(r))
    }

    #[tool(description = "Remove a scene light by id. References in cuts become inactive.")]
    async fn remove_light(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_light(r.id))
    }

    #[tool(
        description = "Add or replace a complete cut by id, including both anchors and beats. Each anchor's lights map overrides intensity and/or colorHex by scene light id before beats. Returns path conflict warnings."
    )]
    async fn upsert_cut(&self, Parameters(r): Parameters<UpsertCutReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_cut(r))
    }

    #[tool(description = "Remove a cut by id, including its anchors, beats and takes. Photos of its takes stay on the disk and are listed.")]
    async fn remove_cut(&self, Parameters(r): Parameters<IdReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.remove_cut(r.id))
    }

    #[tool(description = "Add or replace a bone tag by id on a library asset (asset_id, tag). In memory only. Use sphere or cube for rendered markers.")]
    async fn upsert_bone_tag(&self, Parameters(r): Parameters<UpsertBoneTagReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.upsert_bone_tag(r))
    }

    #[tool(
        description = "Copy a base placement (id, optional new_id) by offset [x,y,z] in world metres (default 0.5 m along X), keeping its group. with_cuts=true also copies what every cut says about it (overrides and placement_path beats, moved along); notCopied lists object clips and shared actions. One undo step."
    )]
    async fn clone_placement(&self, Parameters(r): Parameters<ClonePlacementReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.clone_placement(r))
    }

    #[tool(description = "Change the active render pass (pbr|cel|depth|mask) without moving the camera.")]
    async fn set_render_pass(&self, Parameters(r): Parameters<SetRenderPassReq>) -> Result<CallToolResult, ErrorData> {
        out(self.svc.set_render_pass(r))
    }

    #[tool(description = "Undo one edit. Returns changed=false for empty history.")]
    async fn undo(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.undo())
    }

    #[tool(description = "Redo one undone edit. Returns changed=false for empty history.")]
    async fn redo(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.redo())
    }

    #[tool(
        description = "Render every cut's evaluated start and end into a contact sheet (width, height, pass, out_dir). Returns html and png paths and cutIds. from_takes=true renders nothing and shows the photo of each cut's chosen take, or else its newest one; it returns html, png, columns and tiles [{tile, cutId, take, photo}] instead."
    )]
    async fn export_contact_sheet(&self, Parameters(r): Parameters<ContactSheetReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.export_contact_sheet(r)).await
    }

    #[tool(
        description = "Render a rig's axis test sheet (asset_id, bones?, angle_deg? = 45, width?, height?, out_dir?). Each canonical bone (default: every boneMap entry) is rotated by -angle and +angle about local X, Y and Z, through the boneMap exactly as a pose would be, one pbr render per probe of the asset alone at a 3/4 view. Rows are bone.axis, columns neg | pos. The active scene, library and undo history are unchanged. Returns html and png paths and probes [{ bone, axis, node, nodeAxes, neg, pos }] (nodeAxes: where the canonical unit axis lands on the rig's node)."
    )]
    async fn pose_test_sheet(&self, Parameters(r): Parameters<PoseTestSheetReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.pose_test_sheet(r)).await
    }

    #[tool(
        description = "Render the live camera (width, height, pass: pbr|cel|depth|mask, out_path relative .png). Returns full PNG metadata and a preview up to 512 px unless path_only=true."
    )]
    async fn capture_photo(&self, Parameters(r): Parameters<CaptureTool<CapturePhotoReq>>) -> Result<CallToolResult, ErrorData> {
        self.capture(Shot::Photo(r.request), r.path_only).await
    }

    #[tool(
        description = "Evaluate cut_id at anchor (start by default, or end) or frame without switching cuts. Pass: pbr|cel|depth|mask. take=true keeps everything that the cut shows as a numbered take with this photo (returned as take); its file is always a new one, by default in takes/. set=true writes the pbr picture with depth, semantic IDs and cel beside it and a record of all four (returned as set), all or nothing, by default in sets/; replace=true lets it replace an earlier set. Returns cutId, frame, PNG metadata, dependency and path warnings and a preview up to 512 px unless path_only=true."
    )]
    async fn capture_still(&self, Parameters(r): Parameters<CaptureTool<CaptureStillReq>>) -> Result<CallToolResult, ErrorData> {
        self.capture(Shot::Still(r.request), r.path_only).await
    }

    #[tool(
        description = "Read-only frame report for cut_id at anchor (start by default, or end) or frame (width, height default to the scene's). Returns {cutId, frame, width, height, placements:[{id, visible, screen:[u,v], bounds:{left,top,right,bottom}, height, visibleFraction, landmarks:{head,neck,hand.L,hand.R,eye.L,eye.R:{world,screen}}, headClipped, headTopMargin, headTopSource, torsoHeightFraction, unavailable}]} in normalized viewport units, origin top-left. Set include_body_landmarks to add upper_arm, forearm, thigh, shin and foot on each side. Unavailable values are null with the reason in `unavailable`."
    )]
    async fn frame_report(&self, Parameters(r): Parameters<FrameReportReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.frame_report(r)).await
    }

    #[tool(
        description = "Render the frames of a cut, interpolated between its start and end anchors (cut_id, passes: pbr|cel|depth|mask, from/to frame, width, height, out_dir relative). At most 600 images per call; per-frame progress goes to the log. record=true also writes what the frames show, which export_otio needs. Returns {cutId, frames:[{path,width,height,sha256}]}."
    )]
    async fn render_sequence(&self, Parameters(r): Parameters<RenderSequenceReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.render_sequence(r)).await
    }

    #[tool(
        description = "Move pictures of the open scene that nothing uses to `.trash` in the output directory: photos and sets that no take has, and recorded sequences that a newer one replaces. The first call lists them with a code and changes nothing, and the call with `confirm` moves them. Nothing is deleted, but undo does not bring them back. In doubt a file counts as used."
    )]
    async fn clean_files(&self, Parameters(r): Parameters<CleanFilesReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.clean_files(r)).await
    }

    #[tool(
        description = "Delete what clean_files moved to `.trash` in the output directory, for good. The first call lists it with a code, and the call with `confirm` deletes it. What a take, a scene file or an .otio file names again stays."
    )]
    async fn empty_trash(&self, Parameters(r): Parameters<EmptyTrashReq>) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |s| s.empty_trash(r)).await
    }

    #[tool(description = "Live Linux telemetry: ram_used_mb, ram_available_mb, psi_memory_avg10, vram_used_mb, pressure_level.")]
    async fn get_resource_status(&self) -> Result<CallToolResult, ErrorData> {
        out(self.svc.get_resource_status())
    }
}

#[tool_handler]
impl ServerHandler for RagattaMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }
}

#[cfg(test)]
mod tests;
