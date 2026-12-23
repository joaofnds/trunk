//! Reading a conflicted file for the merge editor, saving what the user made of it and
//! marking files resolved, on a real repository.

mod cleaning;
#[path = "../common/mod.rs"]
mod common;
mod drafts;
mod fixtures;
mod labels;
mod marking;
mod published_index;
mod reading_sides;
mod refusing_to_read;
mod saving;
