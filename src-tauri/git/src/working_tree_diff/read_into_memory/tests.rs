mod file_sizes;

use super::LARGEST_FILE_SHOWN;
use crate::filter_list::ALLOW_UNSAFE;
use file_sizes::is_read_into_memory;

/// `GIT_FILTER_DEFAULT`, which libgit2 passes to write a file into the repository.
const TO_WRITE: u32 = 0;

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
