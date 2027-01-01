//! Single-image capture from the live camera or an evaluated cut snapshot.
use super::*;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CaptureStillReq {
    pub cut_id: String,
    /// start (default) or end. Mutually exclusive with frame.
    pub anchor: Option<String>,
    /// Zero-based frame within the cut.
    pub frame: Option<u32>,
    /// Draw a centre crosshair, thirds grid and each placement's box and ID from the frame report (default false; not for the depth pass).
    #[serde(default)]
    pub overlay: bool,
    /// Optional placement IDs to include in the overlay (requires overlay: true).
    #[serde(default)]
    pub overlay_placements: Option<Vec<String>>,
    /// Optional asset kinds to include in the overlay, e.g. ["Character"] (requires overlay: true).
    #[serde(default)]
    pub overlay_kinds: Option<Vec<String>>,
    /// Keep everything that the cut shows as a numbered take, with this photo. The photo is a new file, by default in `takes/`.
    #[serde(default)]
    pub take: bool,
    /// Write four passes of this frame together: the pbr picture, and depth, semantic IDs and cel beside it. A `.sample.json` file says
    /// what they show, and comes last. All or nothing, and no file is replaced.
    #[serde(default)]
    pub set: bool,
    /// With set: an earlier set with this name may be replaced. Not together with take.
    #[serde(default)]
    pub replace: bool,
    #[serde(flatten)]
    pub photo: CapturePhotoReq,
}

/// What is needed for a record beside the pictures.
struct Recorded {
    set: bool,
    replace: bool,
    scene: String,
    cut: String,
    frame: u32,
    files: BTreeMap<String, String>,
}

/// The program that wrote a record.
pub(super) const TOOL: &str = concat!("scene-cli ", env!("CARGO_PKG_VERSION"));

/// The checksum of a record without its own id.
pub(super) fn record_id(record: &Value) -> String {
    let mut rest = record.clone();
    rest.as_object_mut().map(|r| r.remove("sampleId"));
    ragatta_capture::blob::sha256_hex(rest.to_string().as_bytes())
}

pub(super) fn unwritten(e: std::io::Error) -> ApiError {
    match e.kind() {
        std::io::ErrorKind::AlreadyExists => ApiError::new(409, "exists", e.to_string()),
        std::io::ErrorKind::IsADirectory => ApiError::bad(e.to_string()),
        _ => ApiError::new(500, "io", e.to_string()),
    }
}

pub(crate) enum Shot {
    Photo(CapturePhotoReq),
    Still(CaptureStillReq),
}

impl CaptureStillReq {
    pub(super) fn evaluate(&self, state: &AppState) -> Result<(AppState, u32), ApiError> {
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        if self.cut_id.trim().is_empty() || !Service::valid_cut_filename(&self.cut_id) {
            return Err(ApiError::bad("cut_id must be a single file name component"));
        }
        let mut matches = scene.cuts.iter().filter(|c| c.id == self.cut_id);
        let cut = matches.next().ok_or_else(|| rejected(ReconcileError::UnknownCut(self.cut_id.clone())))?;
        if matches.next().is_some() {
            return Err(ApiError::bad(format!("ambiguous cut_id: {}", self.cut_id)));
        }
        let frames = cut.duration_frames.max(1);
        let frame = match self.frame {
            Some(_) if self.anchor.is_some() => return Err(ApiError::bad("pass anchor or frame, not both")),
            Some(f) if f >= frames => return Err(ApiError::bad(format!("frame {f} must lie inside 0..{frames}"))),
            Some(f) => f,
            None => match anchor(&self.anchor)? {
                CutAnchorMode::Start => 0,
                CutAnchorMode::End => frames - 1,
            },
        };
        Ok((state_at(state, &self.cut_id, frame).map_err(rejected)?, frame))
    }
}

// The renderer can draw a placeholder or a bind pose for unresolved references.
// Check after evaluation and group visibility so only this shot's dependencies count.
fn dependency_warnings(state: &AppState) -> Vec<Value> {
    let mut warnings = Vec::new();
    let Some(scene) = state.active_scene() else { return warnings };
    let all = state.effective_placements();
    for p in all.iter().filter(|p| p.visible) {
        let mut warn = |reason: &str, value: &str| {
            warnings.push(json!({"placementId":p.id,"assetId":p.asset_id,"reason":reason,"value":value}));
        };
        let Some(asset) = state.library.get(&p.asset_id) else {
            warn("missingAsset", &p.asset_id);
            continue;
        };
        match asset.source_uri.as_str() {
            "builtin:box" | "builtin:room" | "builtin:sprite" => {}
            uri if !Path::new(uri).is_file() => warn("missingSource", uri),
            _ => {}
        }
        // Asset import and pose edits already validate each named pose's source clip.
        if let Some(id) = &p.pose_or_anim
            && !scene.pose_ids(asset).any(|known| known == id)
        {
            warn("missingPoseOrClip", id);
        }
        for track in ragatta_capture::acting::face_problems(p, scene, asset) {
            warn("faceNotPlayed", &track);
        }
        for problem in ragatta_capture::acting::problems(p, &state.library, &all) {
            warn("scoreNotPlayed", &problem);
        }
    }
    warnings
}

impl Service {
    pub fn capture_photo(&self, r: CapturePhotoReq) -> ApiResult {
        self.capture_one(Shot::Photo(r), false).map(|(metadata, _)| metadata)
    }

    pub fn capture_still(&self, r: CaptureStillReq) -> ApiResult {
        self.capture_one(Shot::Still(r), false).map(|(metadata, _)| metadata)
    }

    pub(crate) fn capture_one(&self, shot: Shot, preview: bool) -> Result<(Value, Option<Vec<u8>>), ApiError> {
        let state = self.bus.state();
        let (mut frozen, mut recorded) = (None, None);
        let (state, r, selection) = match shot {
            Shot::Photo(r) => (state, r, None),
            Shot::Still(r) => {
                if (r.overlay_placements.is_some() || r.overlay_kinds.is_some()) && !r.overlay {
                    return Err(ApiError::bad("overlay_placements and overlay_kinds require overlay: true"));
                }
                let overlay_kinds = r
                    .overlay_kinds
                    .as_ref()
                    .map(|kinds| kinds.iter().map(|k| parse_enum::<AssetKind>("overlay_kinds", k)).collect::<Result<Vec<_>, _>>())
                    .transpose()?;
                let (at, frame) = r.evaluate(&state)?;
                let at = self.dressed(at)?;
                if r.take {
                    if r.overlay {
                        return Err(ApiError::bad("a take keeps the picture without an overlay"));
                    }
                    let scene = state.active_scene_id.clone().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
                    frozen = Some((scene, take::freeze(&state, &r.cut_id).map_err(rejected)?));
                }
                if r.replace && (r.take || !r.set) {
                    return Err(ApiError::bad("replace is for a set that is no take"));
                }
                if r.set && (r.overlay || r.photo.pass.is_some()) {
                    return Err(ApiError::bad("a set has all four passes, without an overlay"));
                }
                if r.set || r.take {
                    let scene = state.active_scene_id.clone().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
                    let files = takes::asset_files(&at);
                    recorded = Some(Recorded { set: r.set, replace: r.replace, scene, cut: r.cut_id.clone(), frame, files });
                }
                (at, r.photo, Some((r.cut_id, frame, r.overlay, r.overlay_placements, overlay_kinds)))
            }
        };
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let set = recorded.as_ref().is_some_and(|r| r.set);
        let pass = r.pass.as_deref().map(|p| parse_enum("pass", p)).transpose()?.unwrap_or(if set { RenderPassMode::PbrLit } else { state.render_pass });
        let mut warnings = vec![];
        if let Some((id, frame, ..)) = &selection {
            warnings = dependency_warnings(&state);
            if let Some(cut) = scene.cuts.iter().find(|c| &c.id == id) {
                warnings.extend(beats::path_warnings(scene, cut, beats::PathScope::Frame(*frame)));
            }
        }
        let _guard = self.capture_write.lock().unwrap();
        let out_path = match (r.out_path, &selection) {
            (None, Some((id, ..))) if frozen.is_some() => Some(self.free_name("takes", id, "png")?.to_string_lossy().into_owned()),
            (None, Some((id, ..))) if set => Some(self.free_name("sets", &format!("{id}-set"), "png")?.to_string_lossy().into_owned()),
            (given, _) => given,
        };
        let photo_path = out_path.clone();
        let req = CaptureRequest {
            width: r.width.unwrap_or(scene.render_width),
            height: r.height.unwrap_or(scene.render_height),
            pass,
            out_path: self.resolve_out(out_path)?,
        };
        if frozen.is_some() && req.out_path.symlink_metadata().is_ok() {
            return Err(ApiError::new(409, "exists", format!("{} exists, and a photo of a take never replaces a file", req.out_path.display())));
        }
        // Every failure after this point keeps the dependency warnings: they usually explain it.
        let with_warnings = |mut error: ApiError| {
            if !warnings.is_empty() {
                error.body["warnings"] = json!(warnings);
            }
            error
        };
        // The overlay is drawn from the report of this same evaluated state, observed before the state moves into the capture.
        let overlay = match &selection {
            Some((_, _, true, _, _)) if pass == RenderPassMode::Depth => return Err(ApiError::bad("overlay is not available for the depth pass")),
            Some((_, _, true, filter_ids, filter_kinds)) => {
                let mut placements = self.observe_frame(&state, req.width, req.height, false).map_err(with_warnings)?;
                filter_overlay_placements(&mut placements, &state, filter_ids.as_deref(), filter_kinds.as_deref());
                Some(placements)
            }
            _ => None,
        };
        if set && let Some(problem) = lacks_files(&state) {
            return Err(with_warnings(ApiError::new(422, "missingFiles", format!("a set shows only what is there: {problem}"))));
        }
        let mut record = None;
        let started = std::time::Instant::now();
        let mut result = match &recorded {
            Some(of) => {
                let (result, written) = self.publish(state, req, of).map_err(with_warnings)?;
                record = Some(written);
                result
            }
            None => {
                let path = req.out_path.clone();
                self.over_photo(&path, || self.engine.capture(state, req).map_err(|e| with_warnings(e.into())))?
            }
        };
        if let Some(placements) = overlay {
            result.sha256 = draw_overlay(&result.path, &placements).map_err(with_warnings)?;
        }
        self.bus.log.push("info", "photo captured", json!({"path": result.path, "sha256": result.sha256, "ms": started.elapsed().as_millis() as u64}));
        let mut metadata = serde_json::to_value(&result).expect("serializable");
        // Preview readback is optional. A saved PNG remains a successful capture.
        let png = preview.then(|| preview_png(&result.path, &result.sha256)).and_then(|image| match image {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                warnings.push(json!({"reason":"previewUnavailable","message":error.to_string()}));
                None
            }
        });
        if let Some((id, frame, ..)) = &selection {
            metadata["cutId"] = json!(id);
            metadata["frame"] = json!(frame);
            if let Some(record) = record.filter(|_| set) {
                metadata["set"] = record;
            }
            if let Some((scene, taken)) = frozen {
                let files = recorded.map(|r| r.files).unwrap_or_default();
                let (path, sha256) = (photo_path.unwrap_or_default(), result.sha256.clone());
                let photo = Photo { path, sha256, frame: *frame, pass, width: result.width, height: result.height, files };
                let number = self.add_photo(&scene, id, taken, photo).map_err(|mut e| {
                    // The picture is there all the same.
                    e.body["photo"] = metadata.clone();
                    e
                })?;
                metadata["take"] = json!(number);
            }
        }
        if selection.is_some() || !warnings.is_empty() {
            metadata["warnings"] = Value::Array(warnings);
        }
        Ok((metadata, png))
    }

    /// Draws a picture where another one with a record can be. That record goes first, and comes back if the picture stays.
    pub(super) fn over_photo<T>(&self, path: &Path, draw: impl FnOnce() -> Result<T, ApiError>) -> Result<T, ApiError> {
        let old = publish::withdraw(path).map_err(unwritten)?;
        draw().inspect_err(|_| {
            if let Some(record) = old {
                let _ = publish::write(&publish::record_path(path), &record);
            }
        })
    }

    /// Draws one picture or a set beside its final place, and puts all of it there with a record. The caller holds `capture_write`.
    fn publish(&self, state: AppState, req: CaptureRequest, of: &Recorded) -> Result<(CaptureResult, Value), ApiError> {
        publish::recover(&req.out_path)
            .and_then(|()| publish::check_owner(&req.out_path, of.set))
            .and_then(|()| publish::check_free(&req.out_path, of.set, of.replace))
            .map_err(unwritten)?;
        let dir = req.out_path.parent().unwrap_or(Path::new(".")).to_owned();
        std::fs::create_dir_all(&dir).map_err(unwritten)?;
        // It goes when this function ends, whatever happens.
        let draft = tempfile::Builder::new().prefix(".draft-").tempdir_in(&dir).map_err(unwritten)?;
        let passes =
            if of.set { vec![RenderPassMode::PbrLit, RenderPassMode::Depth, RenderPassMode::SemanticMask, RenderPassMode::CelOutline] } else { vec![req.pass] };
        let camera = state.active_camera.clone();
        let shown = state.effective_placements().into_iter().filter(|p| p.visible);
        let labels: BTreeMap<_, _> = shown
            .map(|p| {
                let [r, g, b] = ragatta_capture::frame::mask_rgb(&p.id);
                (p.id, format!("#{r:02x}{g:02x}{b:02x}"))
            })
            .collect();
        let (mut pictures, mut about, mut first) = (vec![], serde_json::Map::new(), None);
        for (pass, (key, end)) in passes.into_iter().zip(publish::PARTS) {
            let out_path = draft.path().join(format!("{key}.png"));
            let result = self.engine.capture(state.clone(), CaptureRequest { pass, out_path: out_path.clone(), ..req.clone() })?;
            let bytes = std::fs::read(&out_path).map_err(unwritten)?;
            let file = publish::part_path(&req.out_path, end);
            about.insert(key.into(), json!({"file": file.file_name().map(|n| n.to_string_lossy()), "pass": pass, "sha256": ragatta_capture::blob::sha256_hex(&bytes), "bytes": bytes.len()}));
            pictures.push((end, bytes));
            first.get_or_insert(CaptureResult { path: req.out_path.clone(), ..result });
        }
        // The pictures were drawn from files that anyone can change meanwhile.
        if takes::asset_files(&state) != of.files {
            return Err(ApiError::new(409, "filesChanged", "a file of the models was changed while the picture was drawn. Nothing was written"));
        }
        let mut record = json!({"schemaVersion": 1, "tool": TOOL, "sceneId": of.scene, "cutId": of.cut, "frame": of.frame, "width": req.width,
            "height": req.height, "camera": camera, "labels": labels, "files": of.files, "pictures": about});
        record["sampleId"] = json!(record_id(&record));
        publish::publish(&req.out_path, &pictures, record.to_string().as_bytes()).map_err(unwritten)?;
        Ok((first.expect("there is always one pass"), record))
    }
}

/// The first file that a frame needs and that is not there. Such a frame would show a placeholder, or fail much later.
fn lacks_files(state: &AppState) -> Option<String> {
    for p in state.effective_placements().into_iter().filter(|p| p.visible) {
        let Some(asset) = state.library.get(&p.asset_id) else { return Some(format!("`{}` has the unknown asset `{}`", p.id, p.asset_id)) };
        if asset.source_uri.starts_with("builtin:") {
            continue;
        }
        let model = PathBuf::from(&asset.source_uri);
        let mut needed = ingest::gltf_dependency_paths(&model).unwrap_or_default();
        needed.insert(0, model);
        if let Some(gone) = needed.iter().find(|path| !path.is_file()) {
            return Some(format!("`{}` needs {}", p.id, gone.display()));
        }
    }
    None
}

/// Filters frame-report entries for the capture overlay by placement ID and/or asset kind.
fn filter_overlay_placements(placements: &mut Vec<Value>, state: &AppState, ids: Option<&[String]>, kinds: Option<&[AssetKind]>) {
    if ids.is_none() && kinds.is_none() {
        return;
    }
    let scene = state.active_scene();
    placements.retain(|entry| {
        let Some(id) = entry.get("id").and_then(Value::as_str) else { return false };
        let id_ok = ids.is_none_or(|wanted| wanted.iter().any(|w| w == id));
        let kind_ok = kinds.is_none_or(|wanted| {
            scene.and_then(|s| s.placements.get(id)).and_then(|p| state.library.get(&p.asset_id)).is_some_and(|a| wanted.contains(&a.kind))
        });
        id_ok && kind_ok
    });
}

/// Draws the framing overlay onto the saved capture and returns the new file's SHA-256.
fn draw_overlay(path: &Path, placements: &[Value]) -> Result<String, ApiError> {
    let failed = |e: String| ApiError::new(500, "capture", format!("overlay failed: {e}"));
    let mut image = image::open(path).map_err(|e| failed(e.to_string()))?.to_rgba8();
    ragatta_capture::frame::draw_overlay(&mut image, placements);
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).map_err(|e| failed(e.to_string()))?;
    publish::write(path, png.get_ref()).map_err(|e| failed(e.to_string()))?;
    Ok(ragatta_capture::blob::sha256_hex(png.get_ref()))
}

fn preview_png(path: &Path, expected_sha256: &str) -> Result<Vec<u8>, String> {
    const LIMIT: u32 = 512;
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let actual_sha256 = ragatta_capture::blob::sha256_hex(&bytes);
    if actual_sha256 != expected_sha256 {
        return Err(format!("capture changed before preview readback (expected {expected_sha256}, found {actual_sha256})"));
    }
    let image = image::load_from_memory(&bytes).map_err(|error| error.to_string())?;
    let small = if image.width().max(image.height()) > LIMIT { image.thumbnail(LIMIT, LIMIT) } else { image };
    let mut png = std::io::Cursor::new(Vec::new());
    small.write_to(&mut png, image::ImageFormat::Png).map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_readback_requires_the_captured_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("capture.png");
        image::RgbaImage::new(8, 8).save(&path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let digest = ragatta_capture::blob::sha256_hex(&bytes);

        assert!(preview_png(&path, &digest).is_ok());
        assert!(preview_png(&path, "different-capture").is_err());
    }
}
