//! Which files the resident models and textures were read from, and whether they are other ones by now.
use super::Resident;
use ragatta_capture::ingest::gltf_dependency_paths;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Length and date of a file. None if it is not there.
type Stamp = Option<(u64, Option<SystemTime>)>;

fn stamp(path: &Path) -> Stamp {
    let about = std::fs::metadata(path).ok()?;
    Some((about.len(), about.modified().ok()))
}

/// The file of a resident entry. Clips have their own entries beside their model.
fn file(key: &str) -> PathBuf {
    let key = key.strip_prefix("\0clip\0").map_or(key, |label| label.rsplit_once('#').map_or(label, |(path, _)| path));
    Path::new("/").join(key.trim_start_matches('/'))
}

#[derive(Default)]
pub(super) struct Read(HashMap<String, Vec<(PathBuf, Stamp)>>);

impl Read {
    /// The entries whose files changed since [`Self::note`]. They are not noted any more.
    pub fn changed(&mut self, resident: &Resident) -> HashSet<String> {
        self.0.retain(|key, _| resident.contains_key(key));
        let changed: HashSet<PathBuf> =
            self.0.iter().filter(|(_, files)| files.iter().any(|(path, was)| stamp(path) != *was)).map(|(key, _)| file(key)).collect();
        // A model and its clips are one file, and go together.
        let gone: HashSet<String> = resident.keys().filter(|key| changed.contains(&file(key))).cloned().collect();
        self.0.retain(|key, _| !gone.contains(key));
        gone
    }

    /// Notes the files of new entries. Call it when they were just asked for.
    pub fn note(&mut self, resident: &Resident) {
        for key in resident.keys() {
            self.0.entry(key.clone()).or_insert_with(|| {
                let path = file(key);
                let model = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"));
                let more = if model { gltf_dependency_paths(&path).unwrap_or_default() } else { vec![] };
                std::iter::once(path).chain(more).map(|p| (p.clone(), stamp(&p))).collect()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_lead_to_their_files() {
        for (key, path) in [("a/b.glb", "/a/b.glb"), ("\0clip\0a/b#1.glb#Animation0", "/a/b#1.glb"), ("/a/c.png", "/a/c.png")] {
            assert_eq!(file(key), Path::new(path));
        }
    }
}
