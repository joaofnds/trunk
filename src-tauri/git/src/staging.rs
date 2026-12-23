//! Moving a file's changes between the working tree and the index.

mod discard;
mod lines;
mod paths;

pub use discard::{DiscardBatch, EmptyParent};
pub use lines::{LineSelection, discard_lines, stage_lines, unstage_lines};
pub use paths::{ensure_no_conflicts, stage_paths, unstage_all, unstage_paths};
