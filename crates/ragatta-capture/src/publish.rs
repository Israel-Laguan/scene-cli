//! Writes pictures so that an interruption never leaves a record beside pictures that it does not describe. Adapted from Il Teatrino.
//!
//! A set is one or more files in one folder and a record about them. The record is the mark that the set is complete: it is written
//! last, and it is gone while pictures are being replaced. `<picture>.publish.json` lists the swap while it runs. The next one who
//! uses the same name brings the old set back with it, or cleans up when the new one was already complete.

use crate::blob::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

/// The pictures of a set: their name in the record, and what their file names end in. The first one can have any pass.
pub const PARTS: [(&str, &str); 4] = [("picture", ""), ("depth", ".depth.png"), ("mask", ".semantic.png"), ("cel", ".cel.png")];

/// One file of a swap. All of them are in the folder of the journal, so it has names and no paths.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Swap {
    name: String,
    part: String,
    backup: String,
    existed: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    /// Checksum of the new record, which tells a finished swap from an interrupted one.
    record: String,
    /// The record is the last one.
    files: Vec<Swap>,
}

impl Journal {
    /// A journal can only name files in its own folder.
    fn check(&self) -> Result<()> {
        let plain = |name: &String| Path::new(name).file_name().is_some_and(|n| n == name.as_str()) && !name.contains(['/', '\\', '\0']);
        let ok = self.files.iter().flat_map(|f| [&f.name, &f.part, &f.backup]).all(plain);
        if ok { Ok(()) } else { Err(Error::new(ErrorKind::InvalidData, "the journal names a file in another folder")) }
    }
}

fn with(path: &Path, end: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// The record of a set, by its first picture.
pub fn record_path(picture: &Path) -> PathBuf {
    with(picture, ".sample.json")
}

/// Another picture of a set, see [`PARTS`].
pub fn part_path(picture: &Path, end: &str) -> PathBuf {
    with(picture, end)
}

fn journal_path(picture: &Path) -> PathBuf {
    with(picture, ".publish.json")
}

fn folder(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

fn name(path: &Path) -> Result<String> {
    let name = path.file_name().and_then(|n| n.to_str());
    name.map(str::to_owned).ok_or_else(|| Error::new(ErrorKind::InvalidInput, format!("{} has no name that can be written down", path.display())))
}

fn exists(path: &Path) -> Result<bool> {
    // A link counts too, also one that leads nowhere.
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound) => Ok(false),
        Err(e) => Err(e),
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Makes earlier renames in a folder last. The files are in place already, so a drive that cannot do this fails nothing.
fn sync(dir: &Path) {
    let _ = fs::File::open(dir).and_then(|d| d.sync_all());
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The record of a picture. An error if there are other pictures in it.
fn own_record(picture: &Path) -> Result<Option<Vec<u8>>> {
    recover(picture)?;
    let bytes = match fs::read(record_path(picture)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let record: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    if PARTS.iter().skip(1).any(|(key, _)| !record["pictures"][key].is_null()) {
        return Err(Error::new(ErrorKind::AlreadyExists, format!("{} belongs to a set. Write the set again, or use another name", picture.display())));
    }
    Ok(Some(bytes))
}

/// Whether a single picture may be written here: over no picture of a set, the first one included.
pub fn check_single(picture: &Path) -> Result<()> {
    check_owner(picture, false)?;
    own_record(picture).map(|_| ())
}

/// Takes the record of a picture away before the picture changes, and returns it for the case that it does not change after all.
pub fn withdraw(picture: &Path) -> Result<Option<Vec<u8>>> {
    check_owner(picture, false)?;
    let record = own_record(picture)?;
    if record.is_some() {
        remove(&record_path(picture))?;
    }
    Ok(record)
}

/// Writes one file whole or not at all. Whoever reads it meanwhile gets the old one.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let part = with(path, &format!(".{}.partial", std::process::id()));
    write_synced(&part, bytes).and_then(|()| fs::rename(&part, path)).inspect_err(|_| _ = fs::remove_file(&part))?;
    sync(folder(path));
    Ok(())
}

/// Finishes or takes back a swap that was interrupted. Does nothing without one.
pub fn recover(picture: &Path) -> Result<()> {
    let journal_file = journal_path(picture);
    let bytes = match fs::read(&journal_file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let journal: Journal = serde_json::from_slice(&bytes)?;
    journal.check()?;
    let dir = folder(picture);
    let done = match fs::read(record_path(picture)) {
        Ok(bytes) => sha256_hex(&bytes) == journal.record,
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        // It may be the new one. The journal stays, so that this can be tried again.
        Err(e) => return Err(e),
    };
    if !done {
        // The record is last in the list, so the old one comes back only after its pictures.
        for file in &journal.files {
            if !file.existed {
                remove(&dir.join(&file.name))?;
            } else if exists(&dir.join(&file.backup))? {
                fs::rename(dir.join(&file.backup), dir.join(&file.name))?;
            }
        }
        sync(dir);
    }
    for file in &journal.files {
        remove(&dir.join(&file.part))?;
        if done {
            remove(&dir.join(&file.backup))?;
        }
    }
    remove(&journal_file)?;
    sync(dir);
    Ok(())
}

/// Whether a picture may be written: not over a part of another set, and a set not over pictures with a record of their own. An
/// interrupted swap on either side is finished first, because that would remove or bring back the shared file later.
pub fn check_owner(picture: &Path, set: bool) -> Result<()> {
    let taken = |what: String| Err(Error::new(ErrorKind::AlreadyExists, what));
    let text = name(picture)?;
    for (key, end) in PARTS.into_iter().skip(1) {
        if set {
            let part = with(picture, end);
            recover(&part)?;
            if exists(&record_path(&part))? {
                return taken(format!("{} has its own record", part.display()));
            }
        }
        if let Some(parent) = text.strip_suffix(end).filter(|n| n.ends_with(".png")) {
            let parent = picture.with_file_name(parent);
            recover(&parent)?;
            match fs::read(record_path(&parent)) {
                Ok(bytes) => {
                    let record: Value = serde_json::from_slice(&bytes)?;
                    if !record["pictures"][key].is_null() {
                        return taken(format!("{} belongs to the set {}", picture.display(), parent.display()));
                    }
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(())
}

/// Whether a set may be written here. It replaces nothing, or with `replace` only an earlier set of which nothing would be left over.
pub fn check_free(picture: &Path, set: bool, replace: bool) -> Result<()> {
    let old = fs::read(record_path(picture)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|_| replace);
    let has = |key: &str| old.as_ref().is_some_and(|r| !r["pictures"][key].is_null());
    let who = if replace { "replace is only for pictures with a record beside them" } else { "a set never replaces a file" };
    for (key, end) in PARTS {
        let path = with(picture, end);
        let written = set || key == "picture";
        // The first picture stands for all passes that a single one can have.
        let mine = if key == "picture" { old.is_some() } else { has(key) };
        if mine && !written {
            return Err(Error::new(
                ErrorKind::AlreadyExists,
                format!("{} would be left over from the set. Write a set again, or use another name", path.display()),
            ));
        }
        if written && !mine && exists(&path)? {
            return Err(Error::new(ErrorKind::AlreadyExists, format!("{} exists, and {who}", path.display())));
        }
    }
    if old.is_none() && exists(&record_path(picture))? {
        return Err(Error::new(ErrorKind::AlreadyExists, format!("{} exists, and {who}", record_path(picture).display())));
    }
    Ok(())
}

/// Writes the pictures of a set, each with the end of its name, and then their record. All or nothing.
pub fn publish(picture: &Path, pictures: &[(&str, Vec<u8>)], record: &[u8]) -> Result<()> {
    recover(picture)?;
    // Before staging, which notes the files that exist.
    check_owner(picture, pictures.len() > 1)?;
    let (dir, pid) = (folder(picture), std::process::id());
    let all = pictures.iter().map(|(end, bytes)| (with(picture, end), bytes.as_slice())).chain([(record_path(picture), record)]);
    let mut files: Vec<Swap> = vec![];
    let mut stage = |path: PathBuf, bytes: &[u8]| -> Result<()> {
        if path.is_dir() {
            return Err(Error::new(ErrorKind::IsADirectory, format!("{} is a folder", path.display())));
        }
        let name = name(&path)?;
        files.push(Swap { part: format!("{name}.{pid}.partial"), backup: format!("{name}.{pid}.backup"), existed: exists(&path)?, name });
        write_synced(&dir.join(&files.last().expect("just added").part), bytes)
    };
    let staged = all.into_iter().try_for_each(|(path, bytes)| stage(path, bytes));
    let clean = |files: &[Swap]| files.iter().for_each(|f| _ = fs::remove_file(dir.join(&f.part)));
    if let Err(e) = staged {
        clean(&files);
        return Err(e);
    }
    let journal = Journal { record: sha256_hex(record), files };
    if let Err(e) = serde_json::to_vec(&journal).map_err(Error::other).and_then(|b| write(&journal_path(picture), &b)) {
        clean(&journal.files);
        return Err(e);
    }
    let swapped = swap(dir, &journal.files);
    sync(dir);
    // This brings the old set back after a failed swap, and only cleans up after a finished one.
    match (swapped, recover(picture)) {
        (Err(e), Err(again)) => Err(Error::new(e.kind(), format!("{e}. The files from before are listed in {}: {again}", journal_path(picture).display()))),
        (Err(e), Ok(())) => Err(e),
        // The new set is complete. What is left over goes the next time.
        (Ok(()), _) => Ok(()),
    }
}

fn swap(dir: &Path, files: &[Swap]) -> Result<()> {
    // Take the old record away before touching the pictures that it describes.
    for file in files.iter().rev().filter(|f| f.existed) {
        fs::rename(dir.join(&file.name), dir.join(&file.backup))?;
    }
    for file in files {
        fs::rename(dir.join(&file.part), dir.join(&file.name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn set(value: u8) -> Vec<(&'static str, Vec<u8>)> {
        PARTS.iter().map(|(key, end)| (*end, format!("{key} {value}").into_bytes())).collect()
    }
    fn one(value: u8) -> Vec<(&'static str, Vec<u8>)> {
        vec![("", vec![value])]
    }
    fn record(value: u8, pictures: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let all: BTreeMap<_, _> = pictures.iter().map(|(end, b)| (PARTS.iter().find(|p| p.1 == *end).unwrap().0, sha256_hex(b))).collect();
        serde_json::json!({"set": value, "pictures": all}).to_string().into_bytes()
    }
    fn put(picture: &Path, value: u8, pictures: &[(&str, Vec<u8>)]) -> Result<()> {
        publish(picture, pictures, &record(value, pictures))
    }
    fn contents(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        let files = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file());
        files.map(|p| (name(&p).unwrap(), fs::read(p).unwrap())).collect()
    }

    /// Whether the swap was done cannot be told then, so nothing is taken back.
    #[test]
    fn a_record_that_cannot_be_read_stops_the_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let picture = dir.path().join("shot.png");
        fs::write(&picture, "new").unwrap();
        fs::create_dir(record_path(&picture)).unwrap();
        let files = vec![Swap { name: "shot.png".into(), part: "shot.png.part".into(), backup: "shot.png.back".into(), existed: false }];
        fs::write(journal_path(&picture), serde_json::to_vec(&Journal { files, record: "x".into() }).unwrap()).unwrap();
        assert!(recover(&picture).is_err());
        assert!(picture.is_file() && journal_path(&picture).is_file());
        fs::remove_dir(record_path(&picture)).unwrap();
        recover(&picture).unwrap();
        assert!(!picture.exists() && !journal_path(&picture).exists());
    }

    /// Stop the swap after every possible rename, and check that the next use of the name finds one whole set.
    #[test]
    fn interrupted_publication_recovers_a_whole_set() {
        for existed in [false, true] {
            for stop in 0..=10 {
                let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
                let (dir, picture) = (dir.path(), dir.path().join("shot.png"));
                if existed {
                    put(&picture, 1, &set(1)).unwrap();
                }
                let old = contents(dir);
                put(&other.path().join("shot.png"), 2, &set(2)).unwrap();
                let new = contents(other.path());
                assert_eq!(new.len(), 5);
                let mut names: Vec<_> = new.keys().cloned().collect();
                names.sort_by_key(|n| n.ends_with(".sample.json"));
                let files: Vec<_> = names
                    .iter()
                    .map(|name| {
                        let (part, backup) = (format!("{name}.part"), format!("{name}.back"));
                        fs::write(dir.join(&part), &new[name]).unwrap();
                        Swap { name: name.clone(), part, backup, existed }
                    })
                    .collect();
                let away = files.iter().rev().filter(|f| f.existed).map(|f| (&f.name, &f.backup));
                let steps: Vec<_> = away.chain(files.iter().map(|f| (&f.part, &f.name))).collect();
                for (from, to) in steps.iter().take(stop) {
                    fs::rename(dir.join(from), dir.join(to)).unwrap();
                }
                let finished = stop >= steps.len();
                // Nobody sees a record during a swap, apart from the untouched old set.
                assert_eq!(record_path(&picture).exists(), finished || (existed && stop == 0));
                let journal = Journal { record: sha256_hex(&new["shot.png.sample.json"]), files };
                fs::write(journal_path(&picture), serde_json::to_vec(&journal).unwrap()).unwrap();
                recover(&picture).unwrap();
                assert_eq!(contents(dir), if finished { new } else { old }, "existed {existed}, stopped after {stop}");
            }
        }
    }

    #[test]
    fn a_failed_replacement_brings_the_old_set_back() {
        let dir = tempfile::tempdir().unwrap();
        let picture = dir.path().join("shot.png");
        put(&picture, 1, &set(1)).unwrap();
        let old = contents(dir.path());
        // A folder at the name of a backup makes that rename fail in the middle.
        let block = with(&picture, &format!(".depth.png.{}.backup", std::process::id()));
        fs::create_dir_all(block.join("x")).unwrap();
        assert!(put(&picture, 2, &set(2)).is_err());
        fs::remove_dir_all(&block).unwrap();
        recover(&picture).unwrap();
        assert_eq!(contents(dir.path()), old);
        put(&picture, 2, &set(2)).unwrap();
        assert_eq!((contents(dir.path()).len(), fs::read(&picture).unwrap()), (5, b"picture 2".to_vec()));
    }

    #[test]
    fn a_set_replaces_nothing_or_only_another_set() {
        let dir = tempfile::tempdir().unwrap();
        let picture = dir.path().join("shot.png");
        assert!(check_free(&picture, true, false).is_ok() && check_free(&picture, true, true).is_ok());
        put(&picture, 1, &set(1)).unwrap();
        assert!(check_free(&picture, true, false).unwrap_err().to_string().contains("never replaces"));
        assert!(check_free(&picture, true, true).is_ok());
        assert!(check_free(&picture, false, true).unwrap_err().to_string().contains("left over"));
        // Pictures without a record are of someone else.
        let other = dir.path().join("other.png");
        fs::write(&other, "x").unwrap();
        assert!(check_free(&other, true, true).is_err());
        let half = dir.path().join("half.png");
        fs::write(with(&half, ".cel.png"), "x").unwrap();
        assert!(check_free(&half, true, true).is_err() && check_free(&half, false, false).is_ok());
    }

    #[test]
    fn pictures_with_shared_names_stay_apart() {
        for end in [".depth.png", ".semantic.png", ".cel.png"] {
            let dir = tempfile::tempdir().unwrap();
            let picture = dir.path().join("shot.png");
            let part = with(&picture, end);
            put(&part, 1, &one(1)).unwrap();
            let before = contents(dir.path());
            assert_eq!(put(&picture, 2, &set(2)).unwrap_err().kind(), ErrorKind::AlreadyExists);
            assert_eq!(contents(dir.path()), before);
            fs::remove_file(record_path(&part)).unwrap();
            put(&picture, 2, &set(2)).unwrap();
            let before = contents(dir.path());
            assert_eq!(put(&part, 3, &one(3)).unwrap_err().kind(), ErrorKind::AlreadyExists);
            assert_eq!(contents(dir.path()), before);
        }
    }

    #[test]
    fn a_late_recovery_does_not_remove_a_newer_picture() {
        for (interrupted, later) in [("", ".depth.png"), (".depth.png", "")] {
            let dir = tempfile::tempdir().unwrap();
            let picture = dir.path().join("shot.png");
            let (first, second) = (with(&picture, interrupted), with(&picture, later));
            // Stopped after the pictures were there and before the record.
            let shared = "shot.png.depth.png".to_string();
            fs::write(dir.path().join(&shared), "interrupted").unwrap();
            let files = vec![Swap { part: format!("{shared}.part"), backup: format!("{shared}.back"), name: shared, existed: false }];
            fs::write(journal_path(&first), serde_json::to_vec(&Journal { record: String::new(), files }).unwrap()).unwrap();
            put(&second, 2, &if later.is_empty() { set(2) } else { one(2) }).unwrap();
            let published = contents(dir.path());
            recover(&first).unwrap();
            assert_eq!(contents(dir.path()), published);
            assert!(published.contains_key("shot.png.depth.png") && !journal_path(&first).exists());
        }
    }

    #[test]
    fn a_folder_and_a_journal_from_elsewhere_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let picture = dir.path().join("in").join("shot.png");
        fs::create_dir_all(with(&picture, ".depth.png")).unwrap();
        assert_eq!(put(&picture, 1, &set(1)).unwrap_err().kind(), ErrorKind::IsADirectory);
        assert!(contents(&dir.path().join("in")).is_empty());
        // A journal must not reach files in other folders.
        fs::write(dir.path().join("mine.txt"), "x").unwrap();
        let files = vec![Swap { name: "../mine.txt".into(), part: "a".into(), backup: "b".into(), existed: false }];
        fs::write(journal_path(&picture), serde_json::to_vec(&Journal { record: String::new(), files }).unwrap()).unwrap();
        assert!(recover(&picture).unwrap_err().to_string().contains("another folder"));
        assert!(dir.path().join("mine.txt").exists());
    }

    #[test]
    fn one_file_is_written_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(contents(dir.path()), BTreeMap::from([("a.png".to_string(), b"two".to_vec())]));
        fs::create_dir_all(dir.path().join("b.png/x")).unwrap();
        assert!(write(&dir.path().join("b.png"), b"x").is_err());
        assert_eq!(contents(dir.path()).len(), 1);
    }
}
