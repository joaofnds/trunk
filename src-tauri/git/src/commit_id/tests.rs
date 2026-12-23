use super::CommitId;
use crate::error::Code;

const WHOLE: &str = "1234567890abcdef1234567890abcdef12345678";

fn refused(written: &str) -> Code {
    written.parse::<CommitId>().unwrap_err().code
}

#[test]
fn reads_a_whole_id() {
    assert_eq!(WHOLE.parse::<CommitId>().unwrap().to_string(), WHOLE);
}

#[test]
fn refuses_part_of_an_id() {
    assert_eq!(refused(&WHOLE[..7]), Code::InvalidOid);
}

#[test]
fn refuses_text_that_is_no_id() {
    assert_eq!(refused("HEAD"), Code::InvalidOid);
}

#[test]
fn shortens_to_the_first_seven_characters() {
    assert_eq!(WHOLE.parse::<CommitId>().unwrap().short(), "1234567");
}
