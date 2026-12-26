mod messages;

use std::path::Path;

use crate::shipped_code::shipped_files;
use messages::messages_naming_the_window;

#[test]
fn a_message_naming_a_part_of_the_window_is_found() {
    let source = r#"
        /// Shown in the editor.
        fn f() -> Error {
            Error::new(format!("{path} is open in a tab: close it"))
        }
        const SCRIPT: &str = "editor.sh";
        const STALE: &str = "The table changed after it was read";
    "#;

    assert_eq!(
        messages_naming_the_window(source),
        ["{path} is open in a tab: close it"]
    );
}

#[test]
fn trunk_git_says_what_happened_and_leaves_the_window_to_its_callers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("git/src/lib.rs");

    let messages: Vec<String> = shipped_files(&root)
        .iter()
        .flat_map(|file| messages_naming_the_window(&std::fs::read_to_string(file).unwrap()))
        .collect();

    assert_eq!(
        messages,
        Vec::<String>::new(),
        "the terminal app shows these too. Say what happened here, and what to do about it in src/lib/window-words.ts"
    );
}
