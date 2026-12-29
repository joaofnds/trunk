use super::FileMode;

#[test]
fn a_file_its_group_may_write_is_a_plain_one() {
    assert_eq!(
        FileMode::of(git2::FileMode::BlobGroupWritable),
        Some(FileMode::Plain)
    );
}

#[test]
fn a_submodule_is_no_file() {
    assert_eq!(FileMode::of(git2::FileMode::Commit), None);
}
