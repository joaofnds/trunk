use super::*;

#[test]
fn a_branch_name_knows_the_ref_it_lives_in() {
    let name: BranchName = "feature/one".parse().unwrap();

    assert_eq!(name.ref_name(), "refs/heads/feature/one");
}

#[test]
fn a_name_that_would_widen_a_refspec_is_refused() {
    assert_eq!(
        "main:other".parse::<BranchName>().unwrap_err().code,
        Code::InvalidRef
    );
}

#[test]
fn a_branch_already_named_with_a_dash_can_be_named() {
    assert_eq!("-x".parse::<BranchName>().unwrap().as_str(), "-x");
}

#[test]
fn no_branch_is_made_with_a_dash_first() {
    assert_eq!(
        BranchName::for_a_new_branch("-x").unwrap_err().code,
        Code::InvalidBranchName
    );
}

#[test]
fn no_branch_is_made_with_the_name_head() {
    assert_eq!(
        BranchName::for_a_new_branch("HEAD").unwrap_err().code,
        Code::InvalidBranchName
    );
}
