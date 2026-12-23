use std::collections::HashMap;

use serde::Deserialize;
use trunk_git::status::Change;

use crate::gui_colors::css_var;
use crate::ui::changed_file::file_line;
use crate::ui::tests::apps::changed;

#[derive(Debug, Deserialize)]
struct Badge {
    letter: String,
    color: String,
}

fn assert_marked_as_in_the_gui(change: Change) {
    let badges: HashMap<String, Badge> = serde_json::from_str(include_str!(
        "../../../../../src/lib/files/status-badges.json"
    ))
    .unwrap();
    let badge = &badges[&format!("{change:?}")];

    let line = file_line(&changed("a.rs", None, change), 20);

    let mark = &line.spans[0];
    assert_eq!(mark.content.trim(), badge.letter);
    assert_eq!(mark.style.fg, Some(css_var(&badge.color)));
}

macro_rules! marks {
    ($($name:ident: $change:expr,)*) => {$(
        #[test]
        fn $name() {
            assert_marked_as_in_the_gui($change);
        }
    )*};
}

marks! {
    a_new_file_is_marked_as_in_the_gui: Change::New,
    a_modified_file_is_marked_as_in_the_gui: Change::Modified,
    a_deleted_file_is_marked_as_in_the_gui: Change::Deleted,
    a_renamed_file_is_marked_as_in_the_gui: Change::Renamed,
    a_file_of_another_type_is_marked_as_in_the_gui: Change::Typechange,
    a_conflicted_file_is_marked_as_in_the_gui: Change::Conflicted,
}
