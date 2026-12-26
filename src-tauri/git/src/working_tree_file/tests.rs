use super::is_binary;

#[test]
fn a_nul_in_the_first_8000_bytes_reads_as_binary() {
    let mut bytes = vec![b'a'; 8000];
    bytes[7999] = 0;

    assert!(is_binary(&bytes));
}

#[test]
fn control_bytes_without_a_nul_read_as_text() {
    assert!(!is_binary(&[1, 2, 3, b'\n', b'A']));
}

#[test]
fn a_nul_past_the_first_8000_bytes_reads_as_text() {
    let mut bytes = vec![b'a'; 8001];
    bytes[8000] = 0;

    assert!(!is_binary(&bytes));
}
