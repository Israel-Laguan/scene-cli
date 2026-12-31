//! What a glTF file claims, contains and can do in Il Teatrino.
//!
//! The editor and the command line tools call the same functions, so their reports agree. Callers supply the bytes of the
//! file and of anything it refers to.

mod capabilities;
pub mod face;
pub mod image;
mod inventory;
pub mod modules;
pub mod report;
pub mod rig;
pub mod shelf;
pub mod tag;
mod uri;

pub use capabilities::{Capability, Status};
pub use face::FaceProfile;
/// They live in the core, which plays them, so that it does not depend on this crate.
pub use il_teatrino_core::{channels, limits};
pub use inventory::{Inventory, texture_image, texture_slots};
pub use report::{ModelReport, inspect};
pub use uri::{decode_data, decode_uri};
