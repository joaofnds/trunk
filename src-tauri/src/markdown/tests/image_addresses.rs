use super::fixtures::{ChangedBlock, asking, asking_in, assert_has, diff_rows, file_rows};
use crate::markdown::document::{Document, has_url_scheme};
use crate::markdown::{MarkdownDiffRequest, MarkdownRow, diff_markdown_blocks};
use crate::repo_path::fixture::REPO;
use std::fs;
use trunk_git::blob_reader::RevSpec;
use trunk_git::test_repo::fixture;

#[test]
fn a_remote_image_keeps_its_own_address() {
    let rows = diff_rows("", "![alt](https://example.com/x.png)\n");

    let [MarkdownRow::Added { html, .. }] = rows.as_slice() else {
        panic!("one added row: {rows:?}");
    };

    assert_has(html, r#"src="https://example.com/x.png""#);
}

#[test]
fn an_image_names_its_repository_as_the_window_does() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("doc.md"), "![logo](logo.png)\n").unwrap();

    let rows = file_rows(&MarkdownDiffRequest {
        asset_repo: "tailnet://delta/r".into(),
        ..asking_in(&repo, "doc.md", RevSpec::Index, RevSpec::WorkingTree)
    });

    let [MarkdownRow::Added { html, .. }] = rows.as_slice() else {
        panic!("one added row: {rows:?}");
    };

    assert_has(
        html,
        r#"src="trunk-asset://asset/?repo=tailnet%3A%2F%2Fdelta%2Fr&amp;rev=working-tree&amp;path=logo.png""#,
    );
}

#[test]
fn each_side_of_a_moved_document_finds_its_images_beside_it() {
    let rows = diff_markdown_blocks(
        "the logo ![logo](img/logo.png)\n",
        "the new logo ![logo](img/logo.png)\n",
        &MarkdownDiffRequest {
            old_path: Some("old/doc.md".into()),
            ..asking("new/doc.md", RevSpec::Head, RevSpec::Index)
        },
    )
    .rows;

    let paragraph = ChangedBlock::only_one_in(&rows);
    assert_has(&paragraph.before, "path=old%2Fimg%2Flogo.png");
    assert_has(&paragraph.after, "path=new%2Fimg%2Flogo.png");
}

fn at_head(path: &str) -> Document<'_> {
    Document {
        repo: &REPO,
        path,
        rev: &RevSpec::Head,
    }
}

mod the_address_of_an_image {
    use super::*;

    fn address(url: &str) -> Option<String> {
        at_head("docs/README.md").image_address(url)
    }

    #[test]
    fn names_the_revision_and_the_path_from_the_repository_root() {
        let address = address("img/logo.png").expect("a local image is given an address");

        assert_has(&address, "rev=head");
        assert_has(&address, "path=docs%2Fimg%2Flogo.png");
    }

    #[test]
    fn is_its_own_when_it_is_remote() {
        assert_eq!(address("https://ex.com/a.png"), None);
    }

    #[test]
    fn is_its_own_when_it_is_an_anchor() {
        assert_eq!(address("#anchor"), None);
    }
}

mod the_path_of_an_image {
    use super::*;

    #[test]
    fn starts_at_the_document() {
        assert_eq!(
            at_head("docs/README.md").path_of("img/logo.png"),
            "docs/img/logo.png"
        );
    }

    #[test]
    fn climbs_out_of_the_document_folder() {
        assert_eq!(
            at_head("docs/README.md").path_of("../assets/x.png"),
            "assets/x.png"
        );
    }

    #[test]
    fn keeps_a_backslash_in_the_document_folder_as_part_of_its_name() {
        assert_eq!(
            at_head("a\\b/README.md").path_of("logo.png"),
            "a\\b/logo.png"
        );
    }

    #[test]
    fn stays_as_written_beside_a_document_at_the_root() {
        assert_eq!(at_head("README.md").path_of("logo.png"), "logo.png");
    }

    #[test]
    fn starts_at_the_repository_root_after_a_slash() {
        assert_eq!(at_head("docs/README.md").path_of("/root.png"), "root.png");
    }

    #[test]
    fn has_the_characters_its_address_encodes() {
        assert_eq!(
            at_head("README.md").path_of("img/my%20logo%20%231.png"),
            "img/my logo #1.png"
        );
    }

    #[test]
    fn leaves_out_the_query_and_the_fragment_of_its_address() {
        assert_eq!(
            at_head("README.md").path_of("logo.svg?raw=true#gh-dark-mode-only"),
            "logo.svg"
        );
    }
}

mod a_url_scheme {
    use super::*;

    #[test]
    fn is_found_in_a_web_address() {
        assert!(has_url_scheme("https://example.com/x.png"));
    }

    #[test]
    fn is_found_in_inline_data() {
        assert!(has_url_scheme("data:image/png;base64,AAA"));
    }

    #[test]
    fn is_missing_from_a_path() {
        assert!(!has_url_scheme("../img/logo.png"));
    }
}
