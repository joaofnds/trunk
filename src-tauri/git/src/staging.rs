//! Moving a file's changes between the working tree and the index. Each change holds its
//! repository, so two of them running at once do not lose one another's work.

mod discard;
mod lines;
mod paths;
mod stage_all;
mod unstage;
mod user_converted;

pub(crate) use discard::{DiscardBatch, EmptyParent};
pub use discard::{discard_all, discard_paths};
pub use lines::{LineActionOutcome, discard_lines};
pub use lines::{LineSelection, stage_lines, unstage_lines};
pub use paths::stage_paths;
pub use stage_all::stage_all;
pub(crate) use unstage::restore_staged_paths;
pub use unstage::unstage_all;
pub use unstage::unstage_paths;
pub use user_converted::converted;
