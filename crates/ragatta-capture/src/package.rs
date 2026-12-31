//! The files that belong to a generated body, by the names that `tools/generators` gives them. Names only say where to look. Whether a
//! garment fits is up to its joints, see `fitting`. Adapted from Il Teatrino.
use serde::Serialize;
use std::path::{Path, PathBuf};

const VARIANTS: [(&str, u8); 9] =
    [("lowpoly", 0), ("lowpoly", 1), ("lowpoly", 2), ("midground", 0), ("midground", 1), ("midground", 2), ("highpoly", 0), ("highpoly", 1), ("highpoly", 2)];
const GARMENTS: [(&str, &str); 4] = [("top", "tunic"), ("top", "jacket"), ("bottom", "shorts"), ("bottom", "trousers")];

/// Where a body is in its package.
#[derive(Debug, Clone, PartialEq)]
struct Place<'a> {
    root: &'a str,
    /// Its name without quality and level, with `archetypes/` before it if it is one.
    stem: &'a str,
    quality: &'static str,
    folder: &'static str,
    lod: u8,
}

fn ending(quality: &str, lod: u8) -> (&'static str, String) {
    match quality {
        "midground" => ("midground/", format!("_mg_lod{lod}")),
        "highpoly" => ("highpoly/", format!("_hp_lod{lod}")),
        _ if lod == 0 => ("", String::new()),
        _ => ("", format!("_lod{lod}")),
    }
}

fn place(path: &str) -> Option<Place<'_>> {
    let file = path.strip_suffix(".glb")?;
    // The plain name fits everything, so the others come first.
    for (quality, lod) in VARIANTS.into_iter().rev() {
        let (folder, end) = ending(quality, lod);
        let Some(name) = file.strip_suffix(&end) else { continue };
        let parent = &name[..name.rfind('/').map_or(0, |i| i + 1)];
        let base = parent.strip_suffix("archetypes/").unwrap_or(parent);
        if let Some(root) = base.strip_suffix(folder) {
            return Some(Place { root, stem: &name[base.len()..], quality, folder, lod });
        }
    }
    None
}

impl Place<'_> {
    fn body(&self, quality: &str, lod: u8) -> String {
        let (folder, end) = ending(quality, lod);
        format!("{}{folder}{}{end}.glb", self.root, self.stem)
    }

    fn garment(&self, slot: &str, variant: &str) -> String {
        let folder = if let Some(body) = self.stem.strip_prefix("archetypes/body_") {
            format!("archetypes/garments/{body}/")
        } else if self.folder.is_empty() {
            String::new()
        } else {
            "garments/".into()
        };
        format!("{}{}{folder}garment_{slot}_{variant}.glb", self.root, self.folder)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    pub quality: &'static str,
    pub lod: u8,
    /// The same body in every quality and level: `quality`, `lod` and its path.
    pub bodies: Vec<(&'static str, u8, PathBuf)>,
    /// `slot`, `variant` and path.
    pub garments: Vec<(&'static str, &'static str, PathBuf)>,
    /// Hair and parts of the face, for a socket on the head.
    pub accessories: Vec<PathBuf>,
    pub props: Vec<PathBuf>,
    /// Textures for the material slot `skin`.
    pub skins: Vec<PathBuf>,
}

fn files(dir: &Path, start: &str, end: &str) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let named = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(start) && n.ends_with(end)) && p.is_file();
    let mut out: Vec<_> = entries.filter(named).collect();
    out.sort();
    out
}

/// What is there beside a body. None if its name is not one that the generators give.
pub fn find(body: &Path) -> Option<Package> {
    let path = body.to_str()?;
    let at = place(path)?;
    let there = |p: String| Some(PathBuf::from(p)).filter(|p| p.is_file());
    let bodies: Vec<_> = VARIANTS.into_iter().filter_map(|(q, lod)| Some((q, lod, there(at.body(q, lod))?))).collect();
    let garments: Vec<_> = GARMENTS.into_iter().filter_map(|(slot, v)| Some((slot, v, there(at.garment(slot, v))?))).collect();
    // Distant bodies have hair and face in one mesh.
    let end = if !at.folder.is_empty() && at.lod == 1 { "_lod1.glb" } else { ".glb" };
    let mut accessories = vec![];
    if at.lod < 2 {
        for kind in ["hair", "face"] {
            let all = files(&PathBuf::from(format!("{}{}{kind}", at.root, at.folder)), "", end);
            accessories.extend(all.into_iter().filter(|p| end != ".glb" || !p.to_string_lossy().ends_with("_lod1.glb")));
        }
    }
    let root = if at.root.is_empty() { Path::new(".") } else { Path::new(at.root) };
    let skins = files(&root.join("textures"), "skin_", ".png");
    let package = Package { quality: at.quality, lod: at.lod, bodies, garments, accessories, props: files(root, "prop_", ".glb"), skins };
    // A file with any other name looks like a plain body. Something has to be beside it.
    (package.bodies.len() > 1 || !package.garments.is_empty()).then_some(package)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_finds_its_package_by_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let all = [
            "human.glb",
            "human_lod1.glb",
            "garment_top_tunic.glb",
            "prop_baton.glb",
            "textures/skin_tan.png",
            "hair/hair_afro.glb",
            "midground/human_mg_lod0.glb",
            "midground/human_mg_lod1.glb",
            "midground/garments/garment_top_jacket.glb",
            "midground/hair/hair_afro.glb",
            "midground/hair/hair_afro_lod1.glb",
            "midground/archetypes/body_old_mg_lod0.glb",
            "midground/archetypes/garments/old/garment_bottom_shorts.glb",
            "highpoly/human_hp_lod2.glb",
            "elsewhere/chair.glb",
        ];
        for file in all {
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join(file), "x").unwrap();
        }
        let found = find(&root.join("human.glb")).unwrap();
        assert_eq!((found.quality, found.lod), ("lowpoly", 0));
        let bodies: Vec<_> = found.bodies.iter().map(|b| (b.0, b.1)).collect();
        assert_eq!(bodies, [("lowpoly", 0), ("lowpoly", 1), ("midground", 0), ("midground", 1), ("highpoly", 2)]);
        assert_eq!(find(&root.join("highpoly/human_hp_lod2.glb")).map(|p| (p.quality, p.lod)), Some(("highpoly", 2)));
        assert_eq!(found.garments, [("top", "tunic", root.join("garment_top_tunic.glb"))]);
        assert_eq!((&found.accessories, &found.props), (&vec![root.join("hair/hair_afro.glb")], &vec![root.join("prop_baton.glb")]));
        assert_eq!(found.skins, [root.join("textures/skin_tan.png")]);
        let far = find(&root.join("midground/human_mg_lod1.glb")).unwrap();
        assert_eq!((far.quality, far.lod, far.accessories), ("midground", 1, vec![root.join("midground/hair/hair_afro_lod1.glb")]));
        assert_eq!(far.garments[0].1, "jacket");
        let old = find(&root.join("midground/archetypes/body_old_mg_lod0.glb")).unwrap();
        assert_eq!(old.garments, [("bottom", "shorts", root.join("midground/archetypes/garments/old/garment_bottom_shorts.glb"))]);
        assert_eq!(find(&root.join("elsewhere/chair.glb")), None);
    }
}
