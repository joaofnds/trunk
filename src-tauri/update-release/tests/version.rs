use trunk_update_release::{Error, stable_version};

fn assert_refused(text: &str) {
    assert_eq!(stable_version(text), Err(Error::Version(text.to_owned())));
}

#[test]
fn a_pre_release_is_refused() {
    assert_refused("1.2.3-rc.1");
}

#[test]
fn build_metadata_is_refused() {
    assert_refused("1.2.3+45");
}

#[test]
fn a_tag_is_refused() {
    assert_refused("v1.2.3");
}
