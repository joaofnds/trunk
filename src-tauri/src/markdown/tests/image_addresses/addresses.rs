use trunk_git::git_path::GitPath;
use trunk_git::rev_spec::RevSpec;

use crate::markdown::document::Document;
use crate::repo_path::fixture::REPO;

pub(super) fn path_beside(document: &str, url: &str) -> GitPath {
    at_head(&document.into()).path_of(url)
}

pub(super) fn address(url: &str) -> Option<String> {
    at_head(&"docs/README.md".into()).image_address(url)
}

fn at_head(path: &GitPath) -> Document<'_> {
    Document {
        repo: &REPO,
        path,
        rev: &RevSpec::Head,
    }
}
