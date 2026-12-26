use crate::conflict_resolution::tests::fixture::read;
use crate::test_repo::TestRepository;

#[track_caller]
pub(super) fn assert_labels(repository: &TestRepository, current: &str, incoming: Option<&str>) {
    let sides = read(repository, "file.txt").unwrap();

    assert_eq!(sides.current_label.as_deref(), Some(current));
    assert_eq!(sides.incoming_label.as_deref(), incoming);
}
