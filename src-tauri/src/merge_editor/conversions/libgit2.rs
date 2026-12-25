use std::path::Path;

use trunk_git::error::TrunkError;

use super::{ATTRIBUTES, CORE, CleanConversions, DRIVER};

/// The conversion inputs of `paths` as libgit2 reads them, or `None` when a filter's
/// name is not UTF-8, which libgit2 cannot look up.
pub(super) fn read(
    repo: &git2::Repository,
    config: &git2::Config,
    paths: &[&str],
) -> Result<Option<CleanConversions>, TrunkError> {
    let mut read = CleanConversions::default();
    for key in CORE {
        read.core.extend(setting(config, key)?);
    }
    for &path in paths {
        let Some(rules) = rules_of(repo, config, path)? else {
            return Ok(None);
        };

        read.paths.insert(path.as_bytes().to_vec(), rules);
    }

    Ok(Some(read))
}

fn rules_of(
    repo: &git2::Repository,
    config: &git2::Config,
    path: &str,
) -> Result<Option<Vec<Vec<u8>>>, TrunkError> {
    let mut rules = Vec::new();
    for name in ATTRIBUTES {
        let raw =
            repo.get_attr_bytes(Path::new(path), name, git2::AttrCheckFlags::FILE_THEN_INDEX)?;
        let value = git2::AttrValue::always_bytes(raw);
        rules.push(rule(value));

        if name == "filter"
            && let git2::AttrValue::Bytes(driver) = value
        {
            let Ok(driver) = std::str::from_utf8(driver) else {
                return Ok(None);
            };

            for option in DRIVER {
                rules.extend(setting(config, &format!("filter.{driver}.{option}"))?);
            }
        }
    }

    Ok(Some(rules))
}

/// An attribute's value, tagged so that a string keeps apart from the state git writes
/// the same way.
fn rule(value: git2::AttrValue<'_>) -> Vec<u8> {
    match value {
        git2::AttrValue::True => vec![1],
        git2::AttrValue::False => vec![0],
        git2::AttrValue::Unspecified => Vec::new(),
        git2::AttrValue::Bytes(bytes) => [&[2], bytes].concat(),
        git2::AttrValue::String(_) => unreachable!("always_bytes returns byte strings"),
    }
}

/// The entry that sets `key`. A key with no value, which means true, stays apart from
/// one with an empty value.
#[expect(
    clippy::disallowed_methods,
    reason = "the value may be any bytes, and is read only where there is one"
)]
fn setting(config: &git2::Config, key: &str) -> Result<Option<Vec<u8>>, git2::Error> {
    match config.get_entry(key) {
        Ok(entry) if entry.has_value() => {
            Ok(Some([key.as_bytes(), b"\n", entry.value_bytes()].concat()))
        }
        Ok(_) => Ok(Some(key.as_bytes().to_vec())),
        Err(error) if error.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
