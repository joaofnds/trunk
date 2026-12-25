use super::fixtures::{
    ChangedBlock, asking, assert_has, assert_lacks, changed, diff_rows, kinds, marked_text,
};
use super::legibility::{illegible_rows, marks};
use crate::commands::markdown::{MarkdownDiffRequest, MarkdownRow, diff_markdown_blocks};
use trunk_git::blob_reader::RevSpec;

#[test]
fn an_edited_image_is_shown_in_both_views() {
    let image = changed("# T\n\n![old](one.svg)\n", "# T\n\n![new](two.svg)\n");

    assert_has(&image.before, "<img");
    assert_has(&image.after, "<img");
    assert_has(image.merged_copy(), "<img");
}

#[test]
fn an_added_image_is_shown() {
    let rows = diff_rows("intro\n", "intro\n\n![a diagram](pieces.svg)\n");

    let [_, MarkdownRow::Added { html, .. }] = rows.as_slice() else {
        panic!("an added image: {rows:?}");
    };
    assert_has(html, "<img");
}

#[test]
fn an_image_moved_to_another_file_is_marked_on_both_sides() {
    let paragraph = changed("![logo](a.png) caption", "![logo](b.png) caption");

    let [before, after] = marked_text(paragraph.merged_copy()).try_into().unwrap();
    assert_has(&before, "path=a.png");
    assert_has(&after, "path=b.png");
}

#[test]
fn an_edited_caption_is_legible() {
    let rows = diff_rows("![rev=1 logo](a.png) tail", "![rev=2 logo](a.png) tail");

    assert_eq!(illegible_rows(&rows), []);
}

/// The address of an image names the side it is shown on, so the same image renders as two
/// different tags.
mod an_unchanged_image {
    use super::*;

    #[test]
    fn leaves_the_same_document_unchanged() {
        let document = "# Title\n\n![logo](./img/logo.png) same caption\n\ntail para";

        assert_eq!(kinds(&diff_rows(document, document)), "UUU");
    }

    #[test]
    fn is_not_marked_beside_an_edited_word() {
        let paragraph = changed("![logo](a.png) caption old", "![logo](a.png) caption new");

        assert_eq!(marked_text(paragraph.merged_copy()), ["old", "new"]);
    }

    #[test]
    fn is_not_tinted_beside_an_edited_item() {
        let list = changed(
            "- ![logo](a.png) one\n- two",
            "- ![logo](a.png) one\n- three",
        );

        assert_eq!(marks(&list.after), 1, "{}", list.after);
        assert_lacks(&list.after, r#""md-added"><img"#);
    }
}

mod an_unchanged_image_of_a_moved_document {
    use super::*;

    fn moved(before: &str, after: &str) -> ChangedBlock {
        let request = MarkdownDiffRequest {
            old_path: Some("a/doc.md".into()),
            ..asking("b/doc.md", RevSpec::Head, RevSpec::Index)
        };

        ChangedBlock::only_one_in(&diff_markdown_blocks(before, after, &request).rows)
    }

    #[test]
    fn is_not_marked_beside_an_edited_word() {
        let paragraph = moved(
            "a para with ![logo](img/logo.png) here\n",
            "a para with ![logo](img/logo.png) HERE\n",
        );

        assert_eq!(marked_text(paragraph.merged_copy()), ["here", "HERE"]);
    }

    #[test]
    fn is_not_tinted_beside_an_edited_item() {
        let list = moved(
            "- alpha\n- ![logo](img/logo.png)\n- gamma\n",
            "- ALPHA\n- ![logo](img/logo.png)\n- gamma\n",
        );

        assert_lacks(&list.before, r#"md-removed"><img"#);
        assert_lacks(&list.after, r#"md-added"><img"#);
    }
}
