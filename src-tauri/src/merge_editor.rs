//! Resolving a conflicted file: its sides, its base, and staging what the user settled on.

mod base;
mod conflict;
mod conversions;
pub(crate) mod highlighting;
mod index;
mod label;
mod line_endings;
mod mark;
mod mode;
mod save;
mod sides;

pub use base::{MergeBaseSelection, MergeBaseView, ShownBase};
pub use conflict::can_take_sides;
pub(crate) use highlighting::MergeLineSpans;
pub(crate) use mark::ConfirmedFile;
pub use mark::{MarkConfirmation, mark_resolved};
pub use save::{Draft, save};
pub use sides::{MergeReadPurpose, MergeSides};
