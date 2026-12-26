use super::*;

fn sent(json: &str) -> GitPath {
    serde_json::from_str(json).unwrap()
}

#[test]
fn a_path_sent_as_text_is_the_bytes_of_the_text() {
    assert_eq!(sent(r#""café.txt""#).as_bytes(), "café.txt".as_bytes());
}

#[test]
fn a_path_sent_as_bytes_is_those_bytes() {
    assert_eq!(sent("[99, 97, 102, 233]").as_bytes(), b"caf\xe9");
}
