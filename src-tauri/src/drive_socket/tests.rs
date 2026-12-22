use super::*;

#[test]
fn binds_over_the_socket_a_quit_instance_left_behind() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join(SOCKET);
    drop(UnixListener::bind(&path).unwrap());

    let listener = bind(dir.path());

    assert!(listener.is_ok(), "got {:?}", listener.err());
}

#[test]
fn withdraws_the_announcement_a_quit_instance_left_behind() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join(LISTENING), "1").unwrap();

    let listener = bind(dir.path());

    assert!(listener.is_ok(), "got {:?}", listener.err());
    assert!(!dir.path().join(LISTENING).exists());
}

#[test]
fn announces_the_listening_process() {
    let dir = tempfile::TempDir::new().unwrap();

    announce_listening(dir.path()).unwrap();

    let announced = std::fs::read_to_string(dir.path().join(LISTENING)).unwrap();
    assert_eq!(announced, std::process::id().to_string());
}

#[test]
fn refuses_a_socket_a_live_instance_answers_on() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join(SOCKET);
    let _live = UnixListener::bind(&path).unwrap();

    assert!(bind(dir.path()).is_err());
}
