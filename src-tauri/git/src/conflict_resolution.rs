mod base;
mod conflict;
mod index;
mod label;
mod line_endings;
mod mark;
mod mode;
mod save;
mod sides;

pub use base::{MergeBaseSelection, MergeBaseView, ShownBase};
pub use conflict::can_take_sides;
pub use mark::{ConfirmedFile, MarkConfirmation, mark_resolved};
pub use save::{Draft, save};
pub use sides::{ConflictSides, MergeReadPurpose};

#[cfg(all(test, unix))]
mod tests;
