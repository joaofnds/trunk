//! Reading a conflicted file for the merge editor, saving what the user made of it and
//! marking files resolved, on a real repository.

mod cleaning;
#[path = "../common/mod.rs"]
#[expect(
    dead_code,
    reason = "the rest of the app's tests use what these do not"
)]
mod common;
mod drafts;
mod fixtures;
mod labels;
mod marking;
mod published_index;
mod reading_sides;
mod refusing_to_read;
mod saving;
mod taking_a_side;
mod windows_line_endings;
