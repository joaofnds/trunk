use trunk_update_release::{Error, stable_version};

#[test]
fn a_pre_release_is_refused() {
    assert_eq!(
        stable_version("1.2.3-rc.1"),
        Err(Error::Version("1.2.3-rc.1".to_owned()))
    );
}

#[test]
fn build_metadata_is_refused() {
    assert_eq!(
        stable_version("1.2.3+45"),
        Err(Error::Version("1.2.3+45".to_owned()))
    );
}

#[test]
fn a_tag_is_refused() {
    assert_eq!(
        stable_version("v1.2.3"),
        Err(Error::Version("v1.2.3".to_owned()))
    );
}
