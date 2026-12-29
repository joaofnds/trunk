mod conflicts;
mod editing;
mod marking;

pub(super) use conflicts::{
    conflicted_between, conflicted_files, conflicted_under_a_name_that_is_not_utf8,
    deleted_on_the_incoming_side, record_every_side_as, record_the_base_as,
    replace_the_incoming_side,
};
pub(super) use editing::{base_of, is_conflicted, read, save, save_over};
pub(super) use marking::{confirm, mark};
