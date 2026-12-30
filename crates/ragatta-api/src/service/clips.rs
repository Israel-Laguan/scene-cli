//! Object clips: keyed moves of placements that cuts play with `object_clip` beats (IT-STAGE-006).
use super::*;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertObjectClipReq {
    /// `{durationSec, speed?, repeat?, pos?, rot?, scale?}`. A track is `{interpolation?: linear|cubic|step, keys: [{atSec, value}]}`,
    /// with metres for pos, a quaternion [x,y,z,w] for rot, and factors for scale, in the space of the placement's group.
    pub clip: ObjectClip,
}

impl Service {
    pub fn upsert_object_clip(&self, id: String, r: UpsertObjectClipReq) -> ApiResult {
        self.dispatch_with(|s| {
            Ok(Diff::UpsertObjectClip { scene_id: s.active_scene_id.clone().ok_or(ReconcileError::NoActiveScene)?, clip_id: id.clone(), clip: r.clip })
        })?;
        self.object_clip_users(id)
    }

    pub fn remove_object_clip(&self, id: String) -> ApiResult {
        self.dispatch_with(|s| Ok(Diff::RemoveObjectClip { scene_id: s.active_scene_id.clone().ok_or(ReconcileError::NoActiveScene)?, clip_id: id.clone() }))?;
        self.object_clip_users(id)
    }

    /// The beats that play a clip, whether it is there or not.
    fn object_clip_users(&self, id: String) -> ApiResult {
        let state = self.bus.state();
        let cuts = state.active_scene().map(|s| s.cuts.as_slice()).unwrap_or_default();
        let plays = |b: &CutBeat| matches!(b, CutBeat::Known(KnownBeat::ObjectClip { clip_id, .. }) if *clip_id == id);
        let users: Vec<_> = cuts.iter().flat_map(|c| c.beats.iter().filter(|b| plays(b)).map(|b| json!({"cutId": c.id, "beatId": b.id()}))).collect();
        Ok(json!({"clipId": id, "playedBy": users}))
    }
}
