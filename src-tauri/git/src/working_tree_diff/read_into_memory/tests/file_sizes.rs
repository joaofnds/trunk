use std::fs::File;

use crate::filter_list::FilterList;
use crate::test_repo::fixture;
use crate::working_tree_diff::read_into_memory::register;

pub(super) fn is_read_into_memory(size: u64, options: u32) -> bool {
    let (dir, repo) = fixture();
    File::create(dir.path().join("f"))
        .unwrap()
        .set_len(size)
        .unwrap();
    register().unwrap();

    !FilterList::load(&repo, &"f".into(), options)
        .unwrap()
        .is_empty()
}
