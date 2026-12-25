use super::ObjectId;
use crate::error::Code;

const WHOLE: &str = "1234567890abcdef1234567890abcdef12345678";

#[test]
fn reads_a_whole_id() {
    assert_eq!(WHOLE.parse::<ObjectId>().unwrap().to_string(), WHOLE);
}

#[test]
fn refuses_part_of_an_id() {
    let refused = WHOLE[..7].parse::<ObjectId>().unwrap_err();

    assert_eq!(refused.code, Code::InvalidOid);
}
