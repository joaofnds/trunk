use crate::fonts::FontFamily;
#[cfg(not(target_os = "macos"))]
use crate::fonts::installed;
#[cfg(target_os = "macos")]
use crate::fonts::installed;

pub(super) fn found(names: &[&str]) -> Vec<FontFamily> {
    installed()
        .into_iter()
        .filter(|family| names.contains(&family.name.as_str()))
        .collect()
}

pub(super) fn monospace(name: &str) -> FontFamily {
    FontFamily {
        name: name.into(),
        monospace: true,
    }
}

pub(super) fn proportional(name: &str) -> FontFamily {
    FontFamily {
        name: name.into(),
        monospace: false,
    }
}
