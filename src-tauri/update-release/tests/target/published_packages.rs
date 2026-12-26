use trunk_update_release::{Target, stable_version};

pub(crate) fn assert_published_as(name: &str, package: &str) {
    let target: Target = serde_json::from_value(name.into()).unwrap();

    assert_eq!(target.name(), name);
    assert_eq!(target.package(&stable_version("1.2.3").unwrap()), package);
}
