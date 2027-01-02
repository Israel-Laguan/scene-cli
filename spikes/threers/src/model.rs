//! A glTF file through threers' own loader.

use ragatta_runtime::bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, Image, ImageSampler, ImageType},
};
use std::path::Path;
use std::sync::Arc;
use threers::ObjectId;
use threers::core::{Bone, Object3D, ObjectArena, ObjectKind, Skeleton};
use threers::loaders::gltf_parser::{Document, GltfOptions, GltfParser};

/// A loaded file. Every picture gets a copy of the nodes; the meshes and textures behind them are shared.
pub struct Model {
    pub nodes: Vec<(ObjectId, Object3D)>,
    /// What threers could not read itself.
    pub refused: Vec<String>,
}

pub fn load(path: &Path) -> Result<Model, String> {
    let doc = Document::from_bytes(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut parser = GltfParser::new(doc, GltfOptions::default()).map_err(|e| e.to_string())?;
    let mut refused = vec![];
    loop {
        let wanted = parser.pending_images().map_err(|e| e.to_string())?;
        if wanted.is_empty() {
            break;
        }
        for want in wanted {
            let (name, bytes) = match (&want.source.uri, want.source.bytes) {
                (_, Some(bytes)) => ("inside the file".to_string(), bytes),
                (Some(uri), None) => (uri.clone(), std::fs::read(path.with_file_name(uri)).map_err(|e| format!("{uri}: {e}"))?),
                _ => return Err("an image without bytes".into()),
            };
            if bytes.starts_with(&[0xff, 0xd8]) {
                let jpeg = threers::utils::jpeg::decode_jpeg(&bytes)?;
                parser.set_image_rgba(want.index, jpeg.width, jpeg.height, jpeg.rgba);
            } else if name.ends_with(".ktx2") {
                match threers::loaders::ktx2::parse(&bytes).and_then(|k| k.to_texture()) {
                    Ok(_) => assert!(parser.set_image_bytes(want.index, &bytes)),
                    Err(e) => {
                        refused.push(format!("{name}: {e}"));
                        let (w, h, rgba) = decode_ktx2(&bytes)?;
                        parser.set_image_rgba(want.index, w, h, rgba);
                    }
                }
            } else if !parser.set_image_bytes(want.index, &bytes) {
                return Err(format!("{name}: no decoder"));
            }
        }
    }
    let mut arena = ObjectArena::new();
    parser.parse(&mut arena).map_err(|e| e.to_string())?;
    refused.extend(parser.warnings.iter().cloned());
    Ok(Model { nodes: arena.nodes.iter().map(|(id, node)| (id, node.clone())).collect(), refused })
}

/// The largest level as RGBA, with Bevy's reader. threers makes the smaller levels itself.
fn decode_ktx2(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let image =
        Image::from_buffer(bytes, ImageType::Extension("ktx2"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD)
            .map_err(|e| e.to_string())?;
    let (w, h, mut data) = (image.width(), image.height(), image.data.ok_or("no pixels")?);
    data.truncate((w * h * 4) as usize);
    Ok((w, h, data))
}

/// Copies the nodes into `arena` and points the skins at the copies. Returns the copies.
pub fn instance(model: &Model, arena: &mut ObjectArena) -> Vec<ObjectId> {
    let copies: std::collections::HashMap<_, _> = model
        .nodes
        .iter()
        .map(|(id, node)| {
            let mut node = node.clone();
            (node.parent, node.children) = (None, vec![]);
            (*id, arena.insert(node))
        })
        .collect();
    let out: Vec<_> = model.nodes.iter().map(|(id, _)| copies[id]).collect();
    for id in &out {
        if let ObjectKind::SkinnedMesh(mesh) = &mut arena.get_mut(*id).unwrap().kind {
            mesh.skeleton = Arc::new(Skeleton::new(mesh.skeleton.bones.iter().map(|b| Bone { node: copies[&b.node], inverse_bind: b.inverse_bind }).collect()));
        }
    }
    out
}
