use super::FileMode;

#[test]
fn a_file_its_group_may_write_is_a_plain_one() {
    assert_eq!(
        FileMode::of(git2::FileMode::BlobGroupWritable),
        Some(FileMode::Plain)
    );
}

#[test]
fn a_commit_in_place_of_a_file_is_a_submodule() {
    assert_eq!(
        FileMode::of(git2::FileMode::Commit),
        Some(FileMode::Submodule)
    );
}
