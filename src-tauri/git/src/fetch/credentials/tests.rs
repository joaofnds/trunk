use super::validate_credential_input;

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
