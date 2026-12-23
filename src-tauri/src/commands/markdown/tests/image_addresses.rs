use super::fixtures::{ChangedBlock, asking, asking_in, assert_has, file_rows};
use crate::commands::markdown::rendering::{
    build_image_rewrite, build_options, has_url_scheme, render_html, resolve_relative,
};
use crate::commands::markdown::{DiffRow, MarkdownDiffRequest, diff_markdown_blocks};
use std::fs;
use trunk_git::blob_reader::RevSpec;
use trunk_git::test_repo::fixture;

#[test]
fn a_local_image_is_rendered_at_the_address_it_is_given() {
    let html = render_html("![alt](img/logo.png)", &build_options(), &|url| {
        Some(format!("trunk-asset://head/{url}"))
    });

    assert_has(&html, r#"src="trunk-asset://head/img/logo.png""#);
}

#[test]
fn an_image_that_is_given_no_address_keeps_its_own() {
    let html = render_html(
        "![alt](https://example.com/x.png)",
        &build_options(),
        &|_| None,
    );

    assert_has(&html, r#"src="https://example.com/x.png""#);
}

#[test]
fn an_image_names_its_repository_as_the_window_does() {
    let (dir, repo) = fixture();
    fs::write(dir.path().join("doc.md"), "![logo](logo.png)\n").unwrap();

    let rows = file_rows(&MarkdownDiffRequest {
        asset_repo: "tailnet://delta/r".into(),
        ..asking_in(&repo, "doc.md", RevSpec::Index, RevSpec::WorkingTree)
    });

    let [DiffRow::Added { html, .. }] = rows.as_slice() else {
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

mod the_address_of_an_image {
    use super::*;

    fn address(url: &str) -> Option<String> {
        build_image_rewrite("/repo", "docs/README.md", &RevSpec::Head)(url)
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

mod a_relative_path {
    use super::*;

    #[test]
    fn starts_at_the_document() {
        assert_eq!(
            resolve_relative("docs", "img/logo.png"),
            "docs/img/logo.png"
        );
    }

    #[test]
    fn climbs_out_of_the_document_folder() {
        assert_eq!(resolve_relative("docs", "../assets/x.png"), "assets/x.png");
    }

    #[test]
    fn stays_as_written_beside_a_document_at_the_root() {
        assert_eq!(resolve_relative("", "logo.png"), "logo.png");
    }

    #[test]
    fn starts_at_the_repository_root_after_a_slash() {
        assert_eq!(resolve_relative("docs", "/root.png"), "root.png");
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
