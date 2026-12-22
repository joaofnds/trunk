use super::config;

#[test]
fn a_watch_leaves_a_symlinked_directory_unfollowed() {
    assert!(!config().follow_symlinks());
}
