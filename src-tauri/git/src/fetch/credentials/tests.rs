use super::super::ssh::SshSettings;
use super::{SshKeys, validate_credential_input};
use std::iter;

const CONTROLS: [&str; 8] = ["%00", "%0a", "%0A", "%0d", "%0D", "\0", "\r", "\n"];

#[test]
fn rejects_a_control_character_in_the_user_of_the_url() {
    let accepted: Vec<&str> = CONTROLS
        .into_iter()
        .filter(|control| {
            validate_credential_input(&format!("https://{control}user@example.test/path"), None)
                .is_ok()
        })
        .collect();

    assert_eq!(accepted, Vec::<&str>::new());
}

#[test]
fn rejects_a_control_character_in_the_path_of_the_url() {
    let accepted: Vec<&str> = CONTROLS
        .into_iter()
        .filter(|control| {
            validate_credential_input(&format!("https://example.test/{control}path"), None).is_ok()
        })
        .collect();

    assert_eq!(accepted, Vec::<&str>::new());
}

#[test]
fn rejects_a_control_character_in_the_username() {
    let accepted: Vec<&str> = ["user\0suffix", "user\rsuffix", "user\nsuffix"]
        .into_iter()
        .filter(|username| {
            validate_credential_input("https://example.test/path", Some(username)).is_ok()
        })
        .collect();

    assert_eq!(accepted, Vec::<&str>::new());
}

#[test]
fn offers_each_identity_that_is_there_once() {
    let home = tempfile::tempdir().unwrap();
    let [missing, first, second] =
        ["missing", "first", "second"].map(|name| home.path().join(name));
    std::fs::write(&first, "a key").unwrap();
    std::fs::write(&second, "a key").unwrap();
    let settings = SshSettings {
        url: "ssh://git@example.test/path".to_owned(),
        username: "git".to_owned(),
        identities: vec![missing, first, second],
        use_agent: false,
    };

    let mut keys = SshKeys::of(Some(&settings));

    assert_eq!(iter::from_fn(|| keys.offer("git")).count(), 2);
}
