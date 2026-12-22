use std::fs::File;

use super::{LARGEST_FILE_SHOWN, register};
use crate::filter_list::{ALLOW_UNSAFE, FilterList};
use crate::test_repo::fixture;

/// `GIT_FILTER_DEFAULT`, which libgit2 passes to write a file into the repository.
const TO_WRITE: u32 = 0;

/// Whether libgit2 reads a file of `size` bytes, with no attributes, into memory of its
/// own under `options`.
fn is_read_into_memory(size: u64, options: u32) -> bool {
    let (dir, repo) = fixture();
    File::create(dir.path().join("f"))
        .unwrap()
        .set_len(size)
        .unwrap();
    register().unwrap();

    !FilterList::load(&repo, "f", options).unwrap().is_empty()
}

#[test]
fn a_diff_reads_a_file_into_memory() {
    assert!(is_read_into_memory(1, ALLOW_UNSAFE));
}

#[test]
fn a_diff_reads_the_largest_file_it_shows_into_memory() {
    assert!(is_read_into_memory(LARGEST_FILE_SHOWN, ALLOW_UNSAFE));
}

#[test]
fn a_diff_hashes_a_larger_file_a_piece_at_a_time() {
    assert!(!is_read_into_memory(LARGEST_FILE_SHOWN + 1, ALLOW_UNSAFE));
}

#[test]
fn a_file_is_written_into_the_repository_a_piece_at_a_time() {
    assert!(!is_read_into_memory(1, TO_WRITE));
}
