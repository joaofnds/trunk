use super::*;

#[test]
fn a_tag_name_knows_the_ref_it_lives_in() {
    let name: TagName = "v1".parse().unwrap();

    assert_eq!(name.ref_name(), "refs/tags/v1");
}

#[test]
fn a_name_that_would_widen_a_refspec_is_refused() {
    assert_eq!(
        "v1:v2".parse::<TagName>().unwrap_err().code,
        Code::InvalidRef
    );
}
