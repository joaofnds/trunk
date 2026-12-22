use super::validate_credential_input;

#[test]
fn rejects_control_characters_in_each_credential_input() {
    for control in ["%00", "%0a", "%0A", "%0d", "%0D", "\0", "\r", "\n"] {
        for url in [
            format!("https://{control}user@example.test/path"),
            format!("https://example.test/{control}path"),
        ] {
            assert!(validate_credential_input(&url, None).is_err());
        }
    }
    for username in ["user\0suffix", "user\rsuffix", "user\nsuffix"] {
        assert!(validate_credential_input("https://example.test/path", Some(username)).is_err());
    }
}
