use crate::drive_key::Key;

pub(super) fn pressed(combo: &str) -> Key {
    combo.parse().expect("a key the drive can press")
}

pub(super) fn refusal(combo: &str) -> String {
    combo
        .parse::<Key>()
        .expect_err("a combination the drive refuses")
        .to_string()
}
