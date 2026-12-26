mod generated;
mod texts;

use super::SelectedLines;
use crate::diff::Origin;
use crate::staging::LineSelection;
use generated::Generated;
use texts::{Choice, every_hunk_applied, every_hunk_reverted, hunks_between};

const CASES: usize = 2_000;

macro_rules! context_cases {
    ($($name:ident: $context:expr,)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn every_hunk_applied_to_the_old_text_gives_the_new_text() {
                let mut generated = Generated::from_seed(1);
                for _ in 0..CASES {
                    let (old, new) = generated.change();

                    let applied = every_hunk_applied(&old, hunks_between(&old, &new, $context));

                    assert_eq!(applied, new, "from {}", old.escape_ascii());
                }
            }

            #[test]
            fn every_hunk_reverted_in_the_new_text_gives_the_old_text() {
                let mut generated = Generated::from_seed(2);
                for _ in 0..CASES {
                    let (old, new) = generated.change();

                    let reverted = every_hunk_reverted(&new, hunks_between(&old, &new, $context));

                    assert_eq!(reverted, old, "from {}", new.escape_ascii());
                }
            }
        }
    )*};
}

context_cases! {
    with_three_lines_of_context: 3,
    with_no_context: 0,
}

#[test]
fn applying_some_lines_gives_what_reverting_the_others_gives() {
    let mut generated = Generated::from_seed(3);
    for _ in 0..CASES {
        let (old, new) = generated.change();
        for hunk in hunks_between(&old, &new, u32::MAX / 4) {
            let (some, others) = generated.split(&hunk.changed_lines());
            let some = SelectedLines::of(hunk.clone(), LineSelection::Lines(&some));
            let others = SelectedLines::of(hunk, LineSelection::Lines(&others));

            let applied = some.map_or_else(|| old.clone(), |lines| lines.applied_to(&old));
            let reverted = others.map_or_else(|| new.clone(), |lines| lines.reverted_in(&new));

            assert_eq!(
                applied,
                reverted,
                "from {} to {}",
                old.escape_ascii(),
                new.escape_ascii()
            );
        }
    }
}

mod when_the_last_line_gained_a_newline {
    use super::*;

    const LINE_ADDED_BELOW: Choice<'_> = Choice {
        old: "one\ntwo",
        new: "one\ntwo\nthree\n",
        chosen: &[],
    };

    #[test]
    fn choosing_both_its_spellings_adds_only_the_newline() {
        let choice = Choice {
            old: "one\ntwo",
            new: "one\ntwo\n",
            chosen: &[(Origin::Delete, "two"), (Origin::Add, "two\n")],
        };

        assert_eq!(choice.applied(), "one\ntwo\n");
    }

    #[test]
    fn choosing_its_new_spelling_alone_adds_only_the_newline() {
        let choice = Choice {
            chosen: &[(Origin::Add, "two\n")],
            ..LINE_ADDED_BELOW
        };

        assert_eq!(choice.applied(), "one\ntwo\n");
    }

    #[test]
    fn taking_back_its_old_spelling_alone_changes_nothing() {
        let choice = Choice {
            chosen: &[(Origin::Delete, "two")],
            ..LINE_ADDED_BELOW
        };

        assert_eq!(choice.reverted(), "one\ntwo\nthree\n");
    }
}

mod when_the_last_line_has_no_newline {
    use super::*;

    const BOTH_ENDS_REWRITTEN: Choice<'_> = Choice {
        old: "one\ntwo\nthree",
        new: "ONE\ntwo\nTHREE",
        chosen: &[(Origin::Delete, "three"), (Origin::Add, "THREE")],
    };

    #[test]
    fn choosing_its_rewrite_leaves_the_first_lines_rewrite_out() {
        assert_eq!(BOTH_ENDS_REWRITTEN.applied(), "one\ntwo\nTHREE");
    }

    #[test]
    fn taking_back_its_rewrite_keeps_the_first_lines_rewrite() {
        assert_eq!(BOTH_ENDS_REWRITTEN.reverted(), "ONE\ntwo\nthree");
    }

    #[test]
    fn choosing_every_line_added_for_it_and_keeping_it_puts_them_all_below_it() {
        let choice = Choice {
            old: "if (a) {\n\tb();\n}",
            new: "if (a) {\n\tb();\n} else {\n\tc();\n}\n",
            chosen: &[
                (Origin::Add, "} else {\n"),
                (Origin::Add, "\tc();\n"),
                (Origin::Add, "}\n"),
            ],
        };

        assert_eq!(
            choice.applied(),
            "if (a) {\n\tb();\n}\n} else {\n\tc();\n}\n"
        );
    }
}

mod when_lines_end_with_a_carriage_return {
    use super::*;

    const LINE_ADDED_BELOW: Choice<'_> = Choice {
        old: "one\r\ntwo",
        new: "one\r\ntwo\r\nthree\r\n",
        chosen: &[],
    };

    #[test]
    fn the_added_lines_end_the_last_line_once() {
        let choice = Choice {
            chosen: &[(Origin::Add, "two\r\n"), (Origin::Add, "three\r\n")],
            ..LINE_ADDED_BELOW
        };

        assert_eq!(choice.applied(), "one\r\ntwo\r\nthree\r\n");
    }

    #[test]
    fn a_line_added_below_the_last_line_ends_it_as_the_others_end() {
        let choice = Choice {
            chosen: &[(Origin::Add, "three\r\n")],
            ..LINE_ADDED_BELOW
        };

        assert_eq!(choice.applied(), "one\r\ntwo\r\nthree\r\n");
    }

    #[test]
    fn a_line_added_below_the_only_line_ends_it_as_the_added_one_ends() {
        let choice = Choice {
            old: "one",
            new: "one\r\ntwo\r\n",
            chosen: &[(Origin::Add, "two\r\n")],
        };

        assert_eq!(choice.applied(), "one\r\ntwo\r\n");
    }

    #[test]
    fn an_old_last_line_taken_back_above_a_kept_line_ends_as_the_others_end() {
        let choice = Choice {
            old: "one\r\ntwo",
            new: "one\r\nTWO\r\n",
            chosen: &[(Origin::Delete, "two")],
        };

        assert_eq!(choice.reverted(), "one\r\ntwo\r\nTWO\r\n");
    }
}
