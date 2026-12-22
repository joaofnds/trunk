use super::*;

#[test]
fn each_rebase_gets_its_own_scratch_directory() {
    let first = new_session_dir().unwrap();
    let second = new_session_dir().unwrap();

    assert_ne!(first.path(), second.path());
}

#[test]
fn the_scratch_directory_goes_away_when_the_rebase_ends() {
    let path = {
        let session = new_session_dir().unwrap();
        assert!(session.path().exists());
        session.path().to_path_buf()
    };

    assert!(
        !path.exists(),
        "a rebase that returns early must not leak its executable editor scripts"
    );
}
