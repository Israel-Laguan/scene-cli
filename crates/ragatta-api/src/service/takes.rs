//! Takes of a cut: photos that keep everything they show, going back to one, and comparing two (IT-STAGE-007, 015 and 018).
use super::*;
use ragatta_capture::blob::sha256_hex;
use ragatta_core::assembly::Component as Part;

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InspectTakeReq {
    /// Number of the take. The chosen one if omitted, else the current one.
    pub take: Option<u32>,
    /// Also compare the photos and the files of the models with what they were. Reads all of them.
    #[serde(default)]
    pub check_files: bool,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct LoadTakeReq {
    /// Number of the take. The chosen one if omitted, else the current one.
    pub take: Option<u32>,
    /// Start from the values of the scene instead. The camera, the beats and who is in shot stay.
    #[serde(default)]
    pub from_scene: bool,
    /// Keep the settings that the cut has now as a take first, if none has them.
    #[serde(default)]
    pub keep: bool,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct MarkTakeReq {
    /// Number of the take. The current one if omitted.
    pub take: Option<u32>,
    /// Whether it is the good one. The settings of the cut stay as they are.
    pub chosen: Option<bool>,
    /// Whether lists can leave it out. Nothing is deleted.
    pub hidden: Option<bool>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct CompareTakesReq {
    /// Number of the first take. The chosen one if omitted.
    pub a: Option<u32>,
    /// Number of the second take. The current one if omitted.
    pub b: Option<u32>,
    /// Also write both photos side by side to this new relative .png file.
    pub out_path: Option<String>,
}

/// The newest two photos of the same frame and pass, or else the newest of each.
fn pair<'a>(a: &[&'a Photo], b: &[&'a Photo]) -> ([Option<&'a Photo>; 2], bool) {
    for right in b.iter().rev() {
        if let Some(left) = a.iter().rev().find(|left| (left.frame, left.pass) == (right.frame, right.pass)) {
            return ([Some(left), Some(right)], true);
        }
    }
    ([a.last().copied(), b.last().copied()], false)
}

/// The takes of a cut, with the number that is meant.
fn wanted<'a>(scene: &'a SceneDoc, cut: &CutDef, number: Option<u32>) -> Result<(&'a CutTakes, u32, &'a Take), ApiError> {
    let none = || ApiError::new(404, "unknownTake", "the cut has no takes yet. capture_still with take makes the first");
    let takes = scene.takes.get(&cut.id).filter(|t| !t.takes.is_empty()).ok_or_else(none)?;
    let number = number.ok_or_else(|| ApiError::bad("no take is chosen or current. Name one"))?;
    let known = || takes.takes.keys().map(u32::to_string).collect::<Vec<_>>().join(", ");
    let take = takes.takes.get(&number).ok_or_else(|| ApiError::new(404, "unknownTake", format!("there is no take {number}. The cut has {}", known())))?;
    Ok((takes, number, take))
}

fn chosen(scene: &SceneDoc, cut: &CutDef) -> Option<u32> {
    scene.takes.get(&cut.id)?.chosen
}
fn current(scene: &SceneDoc, cut: &CutDef) -> Option<u32> {
    scene.takes.get(&cut.id)?.current
}

/// Checksum of the files of each asset that shows in an evaluated frame: the model, what it refers to, the clothes and the textures.
/// Where the files are does not count.
pub(super) fn asset_files(at: &AppState) -> BTreeMap<String, String> {
    let Some(scene) = at.active_scene() else { return BTreeMap::new() };
    let mut paths: BTreeMap<String, std::collections::BTreeSet<PathBuf>> = BTreeMap::new();
    for p in at.effective_placements().into_iter().filter(|p| p.visible) {
        let Some(asset) = at.library.get(&p.asset_id) else { continue };
        let all = paths.entry(p.asset_id.clone()).or_default();
        if !asset.source_uri.starts_with("builtin:") {
            all.insert(PathBuf::from(&asset.source_uri));
        }
        if let Some(assembly) = scene.assembly(asset) {
            for slot in assembly.slots.keys() {
                if let Some((_, Part::Skin { source_uri, .. })) = assembly.worn(slot, &p.assembly_choices) {
                    all.insert(PathBuf::from(source_uri));
                }
            }
        }
        let worn = scene.assembly(asset).into_iter().flat_map(|a| a.worn_materials(&p.assembly_choices));
        all.extend(asset.material_slots.iter().chain(worn).chain(&p.material_overrides).filter_map(post::slot_file).map(PathBuf::from));
    }
    let sum = |path: &PathBuf| std::fs::read(path).map_or_else(|_| "missing".into(), |b| sha256_hex(&b));
    let of = |paths: std::collections::BTreeSet<PathBuf>| {
        let mut all = paths.clone();
        all.extend(paths.iter().flat_map(|p| ingest::gltf_dependency_paths(p).unwrap_or_default()));
        let mut sums: Vec<String> = all.iter().map(sum).collect();
        sums.sort();
        take::short(&json!(sums))
    };
    paths.into_iter().map(|(id, paths)| (id, of(paths))).collect()
}

impl Service {
    /// [`asset_files`] of the first and last frame of a cut, which have what both anchors choose.
    pub(super) fn cut_files(&self, state: &AppState, cut_id: &str) -> Result<BTreeMap<String, String>, ApiError> {
        let cut = state.active_scene().and_then(|s| s.cuts.iter().find(|c| c.id == cut_id));
        let last = cut.map_or(1, |c| c.duration_frames.max(1)) - 1;
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for frame in [0, last] {
            for (id, sum) in asset_files(&state_at(state, cut_id, frame).map_err(rejected)?) {
                out.entry(id).or_default().push(sum);
            }
        }
        Ok(out.into_iter().map(|(id, sums)| (id, take::short(&json!(sums)))).collect())
    }

    /// Puts a photo into the take that has what it shows. `frozen` comes from the state that was photographed.
    pub(super) fn add_photo(&self, scene_id: &str, cut_id: &str, frozen: Take, photo: Photo) -> Result<u32, ApiError> {
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state
            .active_scene()
            .filter(|s| s.id == scene_id)
            .ok_or_else(|| ApiError::new(409, "sceneChanged", "another scene was loaded while the photo was taken"))?;
        let mut takes = scene.takes.get(cut_id).cloned().unwrap_or_default();
        let number = takes.keep(frozen, self.given(scene_id, cut_id));
        takes.add_photo(number, photo);
        self.write_takes(scene_id, cut_id, takes, vec![])?;
        Ok(number)
    }

    /// The highest number that a cut gave out since the start. Undo takes back the count of the cut itself.
    fn given(&self, scene_id: &str, cut_id: &str) -> u32 {
        self.take_numbers.lock().unwrap().get(&(scene_id.to_owned(), cut_id.to_owned())).copied().unwrap_or(0)
    }

    /// The caller holds the transition lock.
    fn write_takes(&self, scene_id: &str, cut_id: &str, takes: CutTakes, mut diffs: Vec<Diff>) -> Result<(), ApiError> {
        let last = takes.last;
        diffs.push(Diff::SetCutTakes { cut_id: cut_id.to_owned(), takes });
        self.dispatch_locked(Diff::Batch { diffs })?;
        let mut numbers = self.take_numbers.lock().unwrap();
        let given = numbers.entry((scene_id.to_owned(), cut_id.to_owned())).or_default();
        *given = last.max(*given);
        Ok(())
    }

    /// Everything that a take froze, and what changed in the scene since.
    pub fn inspect_take(&self, id: String, r: InspectTakeReq) -> ApiResult {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let cut = scene.cut_named(&id).map_err(rejected)?;
        let (_, number, take) = wanted(scene, cut, r.take.or(chosen(scene, cut)).or(current(scene, cut)))?;
        let loaded = take::thaw(&state, &cut.id, take).map_err(rejected)?;
        let mut out = json!({"cutId": cut.id, "number": number, "take": take, "problems": loaded.problems});
        if r.check_files {
            out["files"] = self.check_files(&state, take, loaded.cut)?;
        }
        Ok(out)
    }

    fn check_files(&self, state: &AppState, take: &Take, cut: CutDef) -> ApiResult {
        let mut then = state.clone();
        let id = cut.id.clone();
        let scene = then.active_scene_id.clone().and_then(|id| then.scenes.get_mut(&id));
        if let Some(slot) = scene.and_then(|s| s.cuts.iter_mut().find(|c| c.id == id)) {
            *slot = cut;
        }
        let mut changed = std::collections::BTreeSet::new();
        for photo in &take.photos {
            match self.photo_file(photo).map(std::fs::read) {
                Ok(Ok(bytes)) if sha256_hex(&bytes) == photo.sha256 => {}
                Ok(Ok(_)) => _ = changed.insert(format!("the photo {} is another picture now", photo.path)),
                _ => _ = changed.insert(format!("the photo {} is gone", photo.path)),
            }
            let now = asset_files(&state_at(&then, &id, photo.frame).map_err(rejected)?);
            for (asset, sum) in &photo.files {
                if now.get(asset).is_some_and(|n| n != sum) {
                    changed.insert(format!("the files of asset `{asset}` are other ones than in the photo {}", photo.path));
                }
            }
        }
        Ok(json!({"changed": changed}))
    }

    /// Where a photo is. The path comes from the scene file, so it must not lead out of the output directory.
    fn photo_file(&self, photo: &Photo) -> Result<PathBuf, ApiError> {
        let rel = Path::new(&photo.path);
        let name = rel.file_name().ok_or_else(|| ApiError::bad("a photo needs a file name"))?;
        let path = self.output_directory(rel.parent().unwrap_or(Path::new("")))?.join(name);
        Self::check_destination(&path)?;
        Ok(path)
    }

    /// Gives a cut the settings of a take, or those of the scene, as one undo step. Its name, notes, labels, place and takes stay.
    pub fn load_take(&self, id: String, r: LoadTakeReq) -> ApiResult {
        if r.from_scene && r.take.is_some() {
            return Err(ApiError::bad("start from a take or from the scene, not from both"));
        }
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let cut = scene.cut_named(&id).map_err(rejected)?;
        let mut takes = scene.takes.get(&cut.id).cloned().unwrap_or_default();
        let before = take::freeze(&state, &cut.id).map_err(rejected)?;
        let unsaved = takes.with(&before.print).is_none();
        let loaded = if r.from_scene {
            (None, take::Loaded { cut: take::bare(cut), problems: vec![] })
        } else {
            let (_, number, take) = wanted(scene, cut, r.take.or(chosen(scene, cut)).or(current(scene, cut)))?;
            (Some(number), take::thaw(&state, &cut.id, take).map_err(rejected)?)
        };
        let kept = (r.keep && unsaved).then(|| takes.keep(before, self.given(&scene.id, &cut.id)));
        takes.current = loaded.0;
        let (scene_id, cut_id) = (scene.id.clone(), cut.id.clone());
        if loaded.1.cut != *cut || scene.takes.get(&cut.id).is_some_and(|old| *old != takes) || kept.is_some() {
            self.write_takes(&scene_id, &cut_id, takes, vec![Diff::UpsertCut { cut: loaded.1.cut }])?;
        }
        let mut out = self.inspect_cut(&cut_id)?;
        let lost = (unsaved && !r.keep).then_some("the settings before this were in no take. Undo brings them back");
        out["loaded"] = json!({"take": loaded.0, "keptAs": kept, "replaced": lost, "problems": loaded.1.problems});
        Ok(out)
    }

    /// Changes what is said about a take, and never its settings.
    pub fn mark_take(&self, id: String, r: MarkTakeReq) -> ApiResult {
        if r.chosen.is_none() && r.hidden.is_none() {
            return Err(ApiError::bad("give chosen and/or hidden"));
        }
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let cut = scene.cut_named(&id).map_err(rejected)?;
        let (old, number, _) = wanted(scene, cut, r.take.or(current(scene, cut)))?;
        let mut takes = old.clone();
        match r.chosen {
            Some(true) => takes.chosen = Some(number),
            Some(false) if takes.chosen == Some(number) => takes.chosen = None,
            _ => {}
        }
        if let (Some(hidden), Some(take)) = (r.hidden, takes.takes.get_mut(&number)) {
            std::sync::Arc::make_mut(take).hidden = hidden;
        }
        let summary = takes.summary();
        if takes != *old {
            self.write_takes(&scene.id, &cut.id, takes, vec![])?;
        }
        Ok(json!({"cutId": cut.id, "takes": summary}))
    }

    /// Every setting that differs between two takes, and their photos of the same frame if there are any.
    pub fn compare_takes(&self, id: String, r: CompareTakesReq) -> ApiResult {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let cut = scene.cut_named(&id).map_err(rejected)?;
        let (_, first, a) = wanted(scene, cut, r.a.or(chosen(scene, cut)))?;
        let (_, second, b) = wanted(scene, cut, r.b.or(current(scene, cut)))?;
        if first == second {
            return Err(ApiError::bad("name two different takes"));
        }
        let there = |t: &'_ Take| t.photos.iter().filter(|p| self.photo_file(p).is_ok_and(|f| f.is_file())).cloned().collect::<Vec<_>>();
        let (left, right) = (there(a), there(b));
        let ([x, y], same) = pair(&left.iter().collect::<Vec<_>>(), &right.iter().collect::<Vec<_>>());
        let mut notes = vec![];
        for (number, photo, take) in [(first, x, a), (second, y, b)] {
            if photo.is_none() {
                notes.push(format!("take {number} has no photo{}", if take.photos.is_empty() { "" } else { " any more, because its files are gone" }));
            }
        }
        if !same && x.is_some() && y.is_some() {
            notes.push("the takes have no photo of the same frame, so these show different ones".into());
        }
        let side = |number: u32, p: Option<&Photo>| json!({"take": number, "photo": p.map(|p| &p.path), "frame": p.map(|p| p.frame)});
        let mut out =
            json!({"cutId": cut.id, "a": side(first, x), "b": side(second, y), "sameFrame": same, "differences": take::differences(a, b), "notes": notes});
        if let Some(path) = r.out_path {
            let (Some(x), Some(y)) = (x, y) else { return Err(ApiError::bad(format!("no picture: {}", notes.join(", ")))) };
            let _guard = self.capture_write.lock().unwrap();
            let path = self.resolve_out(Some(path))?;
            let picture = ragatta_capture::sheet::side_by_side(&self.photo_file(x)?, &self.photo_file(y)?).map_err(|e| ApiError::new(500, "capture", e))?;
            let mut png = std::io::Cursor::new(vec![]);
            picture.write_to(&mut png, image::ImageFormat::Png).map_err(|e| ApiError::new(500, "capture", e.to_string()))?;
            self.write_output(&path, png.get_ref())?;
            out["path"] = json!(path);
        }
        Ok(out)
    }

    /// A sheet of the film from photos that exist: of the chosen take, or else the newest that no one hid.
    pub(super) fn sheet_of_takes(&self, r: &ContactSheetReq) -> ApiResult {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let film = scene.film();
        if film.is_empty() || film.len() > MAX_SEQUENCE_IMAGES as usize / 2 {
            return Err(ApiError::bad(format!("a contact sheet requires 1..={} cuts", MAX_SEQUENCE_IMAGES / 2)));
        }
        let _guard = self.capture_write.lock().unwrap();
        let rel = PathBuf::from(r.out_dir.as_deref().unwrap_or("take-sheet"));
        let dir = self.output_directory(&rel)?;
        for file in ["contact-sheet.png", "contact-sheet.html"] {
            Self::check_destination(&dir.join(file))?;
        }
        let photos = scene.takes.values().flat_map(|t| t.takes.values()).flat_map(|t| &t.photos);
        if photos.filter_map(|p| self.photo_file(p).ok()).any(|f| f == dir.join("contact-sheet.png")) {
            return Err(ApiError::new(409, "exists", "the photo of a take is where the sheet would be. Use another out_dir"));
        }
        let (mut tiles, mut rows) = (vec![], vec![]);
        for (cut, place) in film.into_iter().zip(1..) {
            let newest = |take: &Take| take.photos.iter().rev().find_map(|p| Some((p.clone(), self.photo_file(p).ok().filter(|f| f.is_file())?)));
            let takes = scene.takes.get(&cut.id);
            let chosen = takes.and_then(|t| {
                let take = t.takes.get(&t.chosen?).filter(|take| !take.hidden)?;
                Some((t.chosen?, newest(take)?))
            });
            let found = chosen.or_else(|| takes?.takes.iter().rev().filter(|(_, t)| !t.hidden).find_map(|(n, t)| Some((*n, newest(t)?))));
            let text = match &found {
                Some((n, _)) if takes.is_some_and(|t| t.chosen == Some(*n)) => format!("{} frames, chosen take {n}", cut.duration_frames),
                Some((n, _)) => format!("{} frames, take {n}", cut.duration_frames),
                None => format!("{} frames, no photo", cut.duration_frames),
            };
            rows.push(json!({"tile": place, "cutId": cut.id, "take": found.as_ref().map(|f| f.0), "photo": found.as_ref().map(|f| &f.1.0.path)}));
            let picture = found.map(|(_, (photo, file))| {
                let photo = Path::new(&photo.path);
                let name = photo.file_name().unwrap_or_default().to_string_lossy();
                (file, format!("{}{}", film::way(&rel, photo.parent().unwrap_or(Path::new(""))), otio::escape(&name)))
            });
            tiles.push(ragatta_capture::sheet::Tile { title: format!("{place}. {}", if cut.name.is_empty() { &cut.id } else { &cut.name }), text, picture });
        }
        let columns = (tiles.len() as f32).sqrt().ceil().min(6.0) as u32;
        std::fs::create_dir_all(&dir).map_err(|e| ApiError::new(500, "io", e.to_string()))?;
        ragatta_capture::sheet::write_tiles(&dir, &tiles, columns, &scene.name).map_err(|e| ApiError::new(500, "capture", e))?;
        Ok(json!({"html": dir.join("contact-sheet.html"), "png": dir.join("contact-sheet.png"), "columns": columns, "tiles": rows}))
    }
}
