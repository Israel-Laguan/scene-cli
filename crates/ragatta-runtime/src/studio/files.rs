//! Which files the resident models and textures were read from, and whether they are other ones by now.
use super::Resident;
use ragatta_capture::ingest::gltf_dependency_paths;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Length and date of a file, and what tells of a change that keeps both. None if it is not there.
type Stamp = Option<(u64, Option<SystemTime>, [i64; 3])>;

fn stamp(path: &Path) -> Stamp {
    let about = std::fs::metadata(path).ok()?;
    Some((about.len(), about.modified().ok(), inner(&about)))
}

/// Which file it is, and when the system last changed anything of it. Nobody can set that date.
#[cfg(unix)]
fn inner(about: &std::fs::Metadata) -> [i64; 3] {
    use std::os::unix::fs::MetadataExt;
    [about.ino() as i64, about.ctime(), about.ctime_nsec()]
}

#[cfg(not(unix))]
fn inner(_: &std::fs::Metadata) -> [i64; 3] {
    [0; 3]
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

    #[cfg(unix)]
    #[test]
    fn other_bytes_of_the_same_length_and_date_are_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        std::fs::write(&path, "one").unwrap();
        let (was, date) = (stamp(&path), std::fs::metadata(&path).unwrap().modified().unwrap());
        assert_eq!(stamp(&path), was);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "two").unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(date).unwrap();
        let now = stamp(&path);
        assert_eq!((now.unwrap().0, now.unwrap().1), (was.unwrap().0, was.unwrap().1));
        assert_ne!(now, was);
    }
}
