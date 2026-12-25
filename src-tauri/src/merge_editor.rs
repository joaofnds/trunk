//! Resolving a conflicted file: its sides, its base, and staging what the user settled on.

mod base;
mod clean;
mod conflict;
pub(crate) mod highlighting;
mod index;
mod label;
mod mark;
mod mode;
mod save;
mod sides;

pub use base::{MergeBaseSelection, MergeBaseView, ShownBase};
pub(crate) use conflict::check_text_sides;
pub(crate) use highlighting::MergeLineSpans;
pub(crate) use mark::ConfirmedFile;
pub use mark::{MarkConfirmation, mark_resolved};
pub use save::{Draft, save};
pub use sides::{MergeReadPurpose, MergeSides};
