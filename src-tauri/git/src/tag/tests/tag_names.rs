use crate::tag_name::TagName;

pub(super) fn release_name() -> TagName {
    "v1.0.0".parse().unwrap()
}
