use super::*;

/// The families of `names` that are installed, in the order they are listed.
fn found(names: &[&str]) -> Vec<FontFamily> {
    installed()
        .into_iter()
        .filter(|family| names.contains(&family.name.as_str()))
        .collect()
}

fn family(name: &str, monospace: bool) -> FontFamily {
    FontFamily {
        name: name.into(),
        monospace,
    }
}

#[test]
fn lists_the_families_a_mac_comes_with_and_which_are_monospace() {
    assert_eq!(
        found(&["Menlo", "Helvetica", "Courier New"]),
        [
            family("Courier New", true),
            family("Helvetica", false),
            family("Menlo", true),
        ]
    );
}

#[test]
fn takes_a_family_without_letters_for_one_that_is_not_monospace() {
    assert_eq!(found(&["Zapf Dingbats"]), [family("Zapf Dingbats", false)]);
}
