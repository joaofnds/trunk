//! Starting, continuing, skipping and aborting a merge or a rebase, and what the banner
//! says of one under way.

#[path = "../common/mod.rs"]
mod common;
mod conflict_words;
mod failing;
mod fixtures;
mod merging;
mod naming_the_other_side;
mod option_shaped_names;
mod reading_the_state;
mod rebasing;
#[path = "../common/sources.rs"]
mod sources;
mod when_another_writer_runs_meanwhile;
