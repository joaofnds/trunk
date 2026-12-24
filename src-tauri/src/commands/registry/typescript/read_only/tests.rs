use super::read_only;

#[test]
fn marks_the_members_of_each_shape() {
    assert_eq!(
        read_only(r#"{ "kind": "one", old_path?: string, } | { "kind": "none" }"#),
        r#"{ readonly "kind": "one", readonly old_path?: string, } | { readonly "kind": "none" }"#
    );
}

#[test]
fn marks_the_entries_of_a_map() {
    assert_eq!(
        read_only("{ [key in number]: boolean }"),
        "{ readonly [key in number]: boolean }"
    );
}

#[test]
fn marks_a_list() {
    assert_eq!(
        read_only("Array<Array<string>>"),
        "ReadonlyArray<ReadonlyArray<string>>"
    );
}

#[test]
fn leaves_the_words_of_a_doc_comment() {
    assert_eq!(
        read_only("{ \n/**\n * Undone, note: by hand.\n */\nundone: boolean, }"),
        "{ \n/**\n * Undone, note: by hand.\n */\nreadonly undone: boolean, }"
    );
}
