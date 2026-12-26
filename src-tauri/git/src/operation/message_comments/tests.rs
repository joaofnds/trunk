use super::*;

mod the_list_of_conflicts {
    use super::*;

    #[test]
    fn goes_with_the_blank_line_above_it() {
        let prepared = "Merge branch 'feature'\n\n# Conflicts:\n#\ta.txt\n#\tb.txt\n";

        assert_eq!(without_conflict_list(prepared), "Merge branch 'feature'");
    }

    #[test]
    fn leaves_the_lines_the_author_began_with_a_hash() {
        let prepared = "#123 fix the crash\n\n# Steps\nrun it\n\n# Conflicts:\n#\ta.txt";

        assert_eq!(
            without_conflict_list(prepared),
            "#123 fix the crash\n\n# Steps\nrun it"
        );
    }

    #[test]
    fn is_found_whatever_git_comments_with() {
        let prepared = "Pick\n\n// Conflicts:\n//\ta.txt\n";

        assert_eq!(without_conflict_list(prepared), "Pick");
    }

    #[test]
    fn takes_the_cut_line_above_it_along() {
        let prepared = "Pick\n\n# ------------------------ >8 ------------------------\n\
             # Do not modify or remove the line above.\n#\n# Conflicts:\n#\ta.txt\n";

        assert_eq!(without_conflict_list(prepared), "Pick");
    }

    #[test]
    fn is_the_authors_own_when_they_wrote_under_it() {
        let written = "Explain\n\n# Conflicts:\n#\ta.txt\n\nBoth sides moved it.\n";

        assert_eq!(without_conflict_list(written), written);
    }

    #[test]
    fn is_not_there_in_a_message_with_a_line_that_ends_the_same() {
        let written = "Explain Conflicts:\n\nBoth sides moved it.\n";

        assert_eq!(without_conflict_list(written), written);
    }
}

#[test]
fn a_squash_keeps_its_messages_and_loses_gits_headings() {
    let prepared = "# This is a combination of 2 commits.\n\
         # This is the 1st commit message:\n\nFirst\n\n\
         # This is the commit message #2:\n\nSecond\n";

    assert_eq!(without_squash_headings(prepared), "First\n\n\nSecond");
}
