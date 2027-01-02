//! The placements of a picture as node trees, for constraints, grips and scores.

use super::*;
use ragatta_capture::frame::ContactObservation;
use ragatta_capture::tree::{Model, Place, Tree};
use ragatta_core::FkCheckReport;
use std::ops::{Index, IndexMut};

/// How a placement stands, and what its constraints and its score left behind.
pub(super) struct Stand {
    pub placed: Arc<Placed>,
    pub tree: Tree,
    /// The turns of all nodes before a pose or clip landed. None for a placement without a model file.
    pub rest: Option<Vec<Quat>>,
    /// See `rig::rest_gaze`.
    pub gaze: Option<Vec3>,
    /// How much larger than its own size a socket of the model makes it.
    pub size: Option<Vec3>,
    /// How a sprite is turned, whatever it hangs on.
    pub facing: Option<Quat>,
    pub holding: Option<grip::Holding>,
    /// The joints that its constraints move, before and after, to solve those again.
    pub solved: Option<Vec<(usize, Place, Quat)>>,
    /// Where its contacts and its grip should be and are (F-036).
    pub contacts: Option<Vec<ContactObservation>>,
    /// What makes its grip look wrong although it plays.
    pub problems: Vec<String>,
    /// How well its rig takes the shared pose or clip that it plays.
    pub accuracy: Option<FkCheckReport>,
}

impl Stand {
    pub fn new(placed: Placed, tree: Tree) -> Self {
        Self {
            placed: Arc::new(placed),
            tree,
            rest: None,
            gaze: None,
            size: None,
            facing: None,
            holding: None,
            solved: None,
            contacts: None,
            problems: vec![],
            accuracy: None,
        }
    }

    /// One without joints: a box, a sprite or a room.
    pub fn bare(placed: Placed) -> Self {
        Self::new(placed, Tree::new(Arc::new(Model::of_nodes([])), Place::IDENTITY))
    }

    /// Where a node is in the scene.
    pub fn at(&self, node: usize) -> Vec3 {
        self.tree.world(node).w_axis.truncate()
    }

    /// How a node is turned in the scene.
    pub fn turn(&self, node: usize) -> Quat {
        self.tree.world(node).to_scale_rotation_translation().1.normalize()
    }

    pub fn socket_size(&self) -> Vec3 {
        self.size.unwrap_or(Vec3::ONE)
    }

    /// The turn of a node at rest, in the frame of one above it. The root is above all.
    pub fn rest_above(&self, node: usize, above: usize) -> Quat {
        self.tree.model.above(node).take_while(|n| *n != above).fold(Quat::IDENTITY, |q, n| self.rest_of(n) * q)
    }

    pub fn rest_of(&self, node: usize) -> Quat {
        self.rest.as_ref().map_or(Quat::IDENTITY, |rest| rest[node])
    }
}

/// Every placement of the projection by its id.
pub(super) struct Stage {
    pub stands: BTreeMap<String, Stand>,
    /// Where the camera stands, for actors that look into it.
    pub camera: Option<Vec3>,
    pub fitted: grip::Fitted,
}

impl Index<&str> for Stage {
    type Output = Stand;

    fn index(&self, id: &str) -> &Stand {
        &self.stands[id]
    }
}

impl IndexMut<&str> for Stage {
    fn index_mut(&mut self, id: &str) -> &mut Stand {
        self.stands.get_mut(id).expect("no placement leaves the stage")
    }
}
