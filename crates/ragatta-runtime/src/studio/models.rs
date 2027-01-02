//! The model files that were read, for as long as the renderer keeps them.

use super::{Resident, RuntimeError, grip};
use bevy::prelude::Resource;
use ragatta_capture::tree::Model;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// What does not have to be done again for each picture.
#[derive(Resource, Default)]
pub(super) struct Kept {
    models: HashMap<String, Arc<Model>>,
    pub fitted: grip::Fitted,
}

impl Kept {
    /// Reads a file again if the renderer does not have it (any more).
    pub fn forget(&mut self, resident: &Resident) {
        self.models.retain(|path, _| resident.contains_key(path));
    }

    /// The model in a file, by its path from the root of the file system.
    pub fn model(&mut self, path: &str) -> Result<Arc<Model>, RuntimeError> {
        if let Some(model) = self.models.get(path) {
            return Ok(model.clone());
        }
        let model = Arc::new(Model::read(&Path::new("/").join(path)).map_err(RuntimeError::Asset)?);
        self.models.insert(path.to_owned(), model.clone());
        Ok(model)
    }
}
