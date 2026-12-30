//! The film as OpenTimelineIO, for a video editor. Each cut is a clip, with the frames that show it as it is now. Adapted from
//! Il Teatrino.

use crate::model::{CutDef, CutId, SceneDoc};
use crate::notes;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Digits of the frame number in a file name.
pub const DIGITS: usize = 5;

/// Numbered pictures of a whole cut: `<prefix><frame, 5 digits><suffix>` in a folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    /// The folder as a URL, relative to the file. It ends in `/`.
    pub folder: String,
    /// As in the file name. The timeline has it as a part of a URL.
    pub prefix: String,
    pub suffix: String,
    pub width: u32,
    pub height: u32,
}

/// Everything but the characters that a path in a URL can have.
pub fn escape(path: &str) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"-_.~/".contains(b);
    path.bytes().map(|b| if plain(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn time(frames: u32, fps: u32) -> Value {
    json!({"OTIO_SCHEMA": "RationalTime.1", "rate": f64::from(fps), "value": f64::from(frames)})
}

fn range(from: u32, frames: u32, fps: u32) -> Value {
    json!({"OTIO_SCHEMA": "TimeRange.1", "start_time": time(from, fps), "duration": time(frames, fps)})
}

/// The lines of a note that are about a frame. A cut can be shorter by now, and then there is no such frame.
fn markers(text: &str, frames: u32, fps: u32) -> Vec<Value> {
    let one = |t: notes::Tick| {
        let at = range(t.frame.filter(|f| *f < frames)?, 1, fps);
        let color = if t.done { "GREEN" } else { "RED" };
        Some(json!({"OTIO_SCHEMA": "Marker.2", "name": t.text, "color": color, "marked_range": at, "comment": "", "metadata": {"scene_cli": {"done": t.done}}}))
    };
    notes::ticks(text).into_iter().filter_map(one).collect()
}

fn clip(cut: &CutDef, fps: u32, media: Option<&Media>) -> Value {
    let frames = cut.duration_frames.max(1);
    let reference = match media {
        Some(m) => json!({
            "OTIO_SCHEMA": "ImageSequenceReference.1", "name": cut.id, "available_range": range(0, frames, fps), "available_image_bounds": null,
            "target_url_base": m.folder, "name_prefix": escape(&m.prefix), "name_suffix": m.suffix, "start_frame": 0, "frame_step": 1,
            "rate": f64::from(fps), "frame_zero_padding": DIGITS, "missing_frame_policy": "error",
            "metadata": {"scene_cli": {"width": m.width, "height": m.height}},
        }),
        None => json!({"OTIO_SCHEMA": "MissingReference.1", "name": "", "available_range": null, "available_image_bounds": null, "metadata": {}}),
    };
    json!({
        "OTIO_SCHEMA": "Clip.2", "name": cut.name, "source_range": range(0, frames, fps), "effects": [], "markers": markers(&cut.notes, frames, fps),
        "enabled": true, "metadata": {"scene_cli": {"cutId": cut.id, "notes": cut.notes, "labels": cut.labels}},
        "media_references": {"DEFAULT_MEDIA": reference}, "active_media_reference_key": "DEFAULT_MEDIA",
    })
}

/// All cuts in the order of the film, at the frame rate of the scene. A cut without media is a clip without frames.
pub fn timeline(scene: &SceneDoc, media: &BTreeMap<CutId, Media>) -> Value {
    let fps = scene.fps.max(1);
    let clips: Vec<_> = scene.film().into_iter().map(|c| clip(c, fps, media.get(&c.id))).collect();
    let track = json!({"OTIO_SCHEMA": "Track.1", "name": "Cuts", "kind": "Video", "source_range": null, "effects": [], "markers": [], "enabled": true, "metadata": {}, "children": clips});
    let stack = json!({"OTIO_SCHEMA": "Stack.1", "name": "tracks", "source_range": null, "effects": [], "markers": [], "enabled": true, "metadata": {}, "children": [track]});
    json!({"OTIO_SCHEMA": "Timeline.1", "name": scene.name, "global_start_time": null, "metadata": {"scene_cli": {"sceneId": scene.id}}, "tracks": stack})
}
