mod edited_items;

use super::fixtures::{
    added, assert_has, assert_lacks, changed, diff_rows, marked_text, removed, words,
};
use super::legibility::{illegible_rows, marks};

#[test]
fn an_edited_item_marks_only_the_word_that_changed() {
    let list = changed(
        "- keep one\n- old third here\n- keep two",
        "- keep one\n- new third here\n- keep two",
    );

    assert_eq!(marked_text(&list.before), ["old"]);
    assert_eq!(marked_text(&list.after), ["new"]);
    assert_lacks(&list.after, "md-added");
}

#[test]
fn the_merged_copy_is_one_list_with_both_marks() {
    let list = changed(
        "- keep one\n- old third here\n- keep two",
        "- keep one\n- new third here\n- keep two",
    );

    assert_eq!(list.merged_copy().matches("<ul").count(), 1);
    assert_has(list.merged_copy(), &removed("old"));
    assert_has(list.merged_copy(), &added("new"));
}

#[test]
fn a_removed_clause_is_marked_whole() {
    let kept =
        "On conflict, the more specific rule governs. A language file wins over this core file.";
    let clause = "The repo's own file wins over this skill.";
    let before = kept.replace("A language", &format!("{clause} A language"));

    let list = changed(
        &format!("- {before}\n- Resolve conflicts out loud."),
        &format!("- {kept}\n- Resolve conflicts out loud."),
    );

    let [marked] = marked_text(&list.before).try_into().unwrap();
    assert_eq!(marked.trim(), clause);
    assert_lacks(&list.before, "md-removed");
    assert_eq!(marks(&list.after), 0, "{}", list.after);
}

#[test]
fn a_reflow_around_an_edit_leaves_no_mark_on_whitespace() {
    let list = changed(
        "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n  wins over this skill. A language file wins over this core file. The doctrine holds\n  the reasons at principle level and wins where this skill seems to differ from it.\n- Resolve conflicts out loud.",
        "- On conflict, the more specific rule governs. A language file wins over this core\n  file. The doctrine holds the reasons at principle level and wins where this skill\n  seems to differ from it.\n- Resolve conflicts out loud.",
    );

    let blank = |marked: Vec<String>| marked.iter().any(|text| text.trim().is_empty());
    assert!(!blank(marked_text(&list.before)), "{}", list.before);
    assert!(!blank(marked_text(&list.after)), "{}", list.after);
}

#[test]
fn a_rewritten_item_is_tinted_whole() {
    let list = changed(
        "- keep one\n- the quick brown fox jumps over the lazy dog",
        "- keep one\n- metrics are flushed every thirty seconds regardless",
    );

    assert_has(&list.before, "md-removed");
    assert_has(&list.after, "md-added");
    assert_lacks(&list.before, "md-word");
    assert_lacks(&list.after, "md-word");
}

#[test]
fn an_added_item_is_the_only_one_tinted() {
    let list = changed(
        "- keep one\n- keep two",
        "- keep one\n- brand new item\n- keep two",
    );

    assert_has(&list.after, r#"<li class="md-added">brand new item</li>"#);
    assert_eq!(marks(&list.after), 1, "{}", list.after);
}

mod a_removed_item {
    use super::*;

    #[test]
    fn is_tinted_where_it_stood_in_the_merged_copy() {
        let list = changed(
            "- keep one\n- doomed item\n- keep two",
            "- keep one\n- keep two",
        );

        assert_eq!(list.before_lines, [1, 3]);
        assert_eq!(words(list.merged_copy()), "keep one doomed item keep two");
        assert_has(
            list.merged_copy(),
            r#"<li class="md-removed">doomed item</li>"#,
        );
    }

    #[test]
    fn stays_in_the_merged_copy_after_an_edited_item() {
        let list = changed(
            "- keep\n- alpha one x\n- beta two y\n- gamma three z",
            "- keep\n- alpha uno x\n- beta dos y",
        );

        assert_has(
            list.merged_copy(),
            r#"<li class="md-removed">gamma three z</li>"#,
        );
        assert_has(list.merged_copy(), &added("uno"));
    }
}

mod an_edit_to_the_markup_of_an_item {
    use super::edited_items::unbolded;
    use super::*;

    #[test]
    fn marks_the_words_it_changed() {
        let list = unbolded();

        assert_has(&list.before, &removed("<strong>x</strong>"));
        assert_has(&list.after, &format!("<li>{} item</li>", added("x")));
    }

    #[test]
    fn shows_both_versions_of_the_words_in_the_merged_copy() {
        let list = unbolded();

        assert_eq!(words(list.merged_copy()), "x x item keep");
    }

    #[test]
    fn marks_a_link_that_leads_somewhere_else() {
        let list = changed(
            "- Read the [wiki](old.md)\n- keep",
            "- Read the [wiki](new.md)\n- keep",
        );

        assert_has(
            list.merged_copy(),
            r#"<del class="md-word-delete"><a href="old.md""#,
        );
        assert_has(
            list.merged_copy(),
            r#"<ins class="md-word-add"><a href="new.md""#,
        );
    }

    #[test]
    fn shows_a_task_both_open_and_done_in_the_merged_copy() {
        let list = changed("- [ ] one\n- [ ] two", "- [x] one\n- [ ] two");

        let (open, done) = list
            .merged_copy()
            .split_once("md-added")
            .expect("a new item");
        assert_has(open, "md-removed");
        assert_lacks(open, "checked");
        assert_has(done, "checked");
    }

    #[test]
    fn is_tinted_when_it_changed_every_word() {
        let list = changed("- **one**", "- one");

        assert_has(
            list.merged_copy(),
            r#"<li class="md-removed"><strong>one</strong></li>"#,
        );
        assert_has(list.merged_copy(), r#"<li class="md-added">one</li>"#);
    }

    #[test]
    fn is_tinted_when_it_changed_only_a_comment() {
        let list = changed(
            "- alpha <!-- old --> beta gamma delta\n- keep",
            "- alpha <!-- new --> beta gamma delta\n- keep",
        );

        assert_has(&list.before, "md-removed");
        assert_has(&list.after, "md-added");
        assert_lacks(&list.before, "md-word");
    }
}

mod carries_no_tint {
    use super::*;

    #[test]
    fn on_a_reflowed_item() {
        let list = changed(
            "- alpha beta\n  gamma delta\n- keep",
            "- alpha beta gamma delta\n- keep",
        );

        assert!(list.renders_identically);
        assert!(!list.has_tints);
    }

    #[test]
    fn on_items_whose_bullets_changed() {
        let list = changed("- one\n- two", "* one\n* two");

        assert!(!list.has_tints);
    }
}

mod has_no_merged_copy {
    use super::*;

    #[test]
    fn of_a_list_whose_bullets_became_numbers() {
        let list = changed("- one\n- two", "1. one\n2. two");

        assert_eq!(list.merged, None);
    }

    #[test]
    fn of_a_list_whose_numbers_became_bullets() {
        let list = changed("1. one\n2. two", "- one\n- two");

        assert_eq!(list.merged, None);
    }

    #[test]
    fn of_a_quoted_list_whose_bullets_became_numbers() {
        let list = changed("> - one\n> - two", "> 1. one\n> 2. two");

        assert_eq!(list.merged, None);
    }

    #[test]
    fn of_a_list_whose_numbers_start_elsewhere() {
        let list = changed("1. one\n2. two", "5. one\n6. two");

        assert_eq!(list.merged, None);
    }
}

#[test]
fn an_item_edited_as_its_list_became_numbered_is_marked_in_both_copies() {
    let list = changed("- one old\n- two", "1. one new\n2. two");

    assert_eq!(list.merged, None);
    assert_has(&list.before, &removed("old"));
    assert_has(&list.after, &added("new"));
}

/// The list and its only item start and end at the same place in the source, so looking an
/// item up by its place once found the list.
#[test]
fn an_edited_item_alone_in_its_list_is_marked_inside_the_list() {
    let list = changed("- one", "- ONE");

    let (outside, _) = list.merged_copy().split_once("<ul>").expect("a list");
    assert_eq!(marks(outside), 0);
    assert_eq!(illegible_rows(&diff_rows("- one", "- ONE")), []);
}

#[test]
fn an_edited_task_is_marked() {
    let list = changed("- [ ] one\n- [ ] two", "- [ ] ONE\n- [ ] two");

    assert!(marks(list.merged_copy()) > 0, "{}", list.merged_copy());
}
