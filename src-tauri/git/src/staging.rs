mod discard;
mod lines;
mod paths;
mod selected_lines;
mod stage_all;
#[cfg(test)]
mod test_staging;
mod unstage;
mod user_converted;

pub(crate) use discard::{DiscardBatch, EmptyParent};
pub use discard::{discard_all, discard_paths};
pub use lines::{LineActionOutcome, discard_lines};
pub use lines::{stage_lines, unstage_lines};
pub use paths::stage_paths;
pub use selected_lines::LineSelection;
pub use stage_all::stage_all;
pub(crate) use unstage::restore_staged_paths;
pub use unstage::unstage_all;
pub use unstage::unstage_paths;
pub use user_converted::converted;
