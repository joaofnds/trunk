mod logos;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_oid, one_commit};
use crate::diff::fixtures::contents::content_id;
use logos::{EDITED_LOGO, LOGO, edited_logo};

mod in_a_commit {
    use super::*;

    #[test]
    fn a_file_of_raw_bytes_is_flagged_binary() {
        let ctx = edited_logo();

        let diff = ctx.diff_commit_file(&head_oid(&ctx), "logo.png").unwrap();

        assert!(diff.is_binary);
    }

    #[test]
    fn an_edited_file_reports_its_size_before_and_after() {
        let ctx = edited_logo();

        let diff = ctx.diff_commit_file(&head_oid(&ctx), "logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (Some(6), Some(8)));
    }

    #[test]
    fn a_file_the_attributes_mark_binary_reports_its_size_before_and_after() {
        let ctx = TestContext::builder()
            .with_file(".gitattributes", "*.png binary\n")
            .with_binary_file("logo.png", LOGO)
            .with_commit("Add the logo")
            .with_binary_file("logo.png", EDITED_LOGO)
            .with_commit("Change the logo")
            .build();

        let diff = ctx.diff_commit_file(&head_oid(&ctx), "logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (Some(6), Some(8)));
    }

    #[test]
    fn an_added_file_has_no_size_before() {
        let ctx = TestContext::builder()
            .with_binary_file("logo.png", LOGO)
            .with_commit("Add the logo")
            .build();

        let diff = ctx.diff_commit_file(&head_oid(&ctx), "logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (None, Some(6)));
    }

    #[test]
    fn a_deleted_file_has_no_size_after() {
        let ctx = TestContext::builder()
            .with_binary_file("logo.png", LOGO)
            .with_commit("Add the logo")
            .with_removed_file("logo.png")
            .with_commit("Remove the logo")
            .build();

        let diff = ctx.diff_commit_file(&head_oid(&ctx), "logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (Some(6), None));
    }
}

mod staged {
    use super::*;

    #[test]
    fn a_file_of_raw_bytes_is_flagged_binary() {
        let ctx = one_commit();
        ctx.write("logo.png", LOGO);
        ctx.stage_file("logo.png").unwrap();

        let diff = ctx.diff_staged("logo.png").unwrap();

        assert!(diff.is_binary);
    }

    #[test]
    fn an_edited_file_reports_its_size_at_head_and_in_the_index() {
        let ctx = edited_logo();
        ctx.write("logo.png", b"\x89P\0");
        ctx.stage_file("logo.png").unwrap();

        let diff = ctx.diff_staged("logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (Some(8), Some(3)));
    }
}

mod unstaged {
    use super::*;

    #[test]
    fn a_file_of_raw_bytes_is_flagged_binary() {
        let ctx = edited_logo();
        ctx.write("logo.png", LOGO);

        let diff = ctx.diff_unstaged("logo.png").unwrap();

        assert!(diff.is_binary);
    }

    #[test]
    fn an_edited_file_reports_its_size_in_the_index_and_on_disk() {
        let ctx = edited_logo();
        ctx.write("logo.png", LOGO);

        let diff = ctx.diff_unstaged("logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (Some(8), Some(6)));
    }

    #[test]
    fn an_edited_file_names_the_content_on_each_side() {
        let ctx = edited_logo();
        ctx.write("logo.png", LOGO);

        let diff = ctx.diff_unstaged("logo.png").unwrap();

        assert_eq!(
            (diff.old_id, diff.new_id),
            (Some(content_id(EDITED_LOGO)), Some(content_id(LOGO)))
        );
    }

    #[test]
    fn an_untracked_file_has_a_size_and_content_on_the_new_side_alone() {
        let ctx = one_commit();
        ctx.write("logo.png", LOGO);

        let diff = ctx.diff_unstaged("logo.png").unwrap();

        assert_eq!((diff.old_size, diff.new_size), (None, Some(6)));
        assert_eq!((diff.old_id, diff.new_id), (None, Some(content_id(LOGO))));
    }
}
