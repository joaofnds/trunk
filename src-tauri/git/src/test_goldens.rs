use std::path::Path;

/// Whether the script that sets `variable` runs this test to rewrite what it compares with.
#[expect(
    clippy::disallowed_methods,
    reason = "scripts/graph-accept.sh and scripts/graph-capture.sh ask for new files through it"
)]
pub(crate) fn is_asked_through(variable: &str) -> bool {
    std::env::var_os(variable).is_some()
}

pub(crate) fn write(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().expect("a golden has a parent"))
        .expect("create the folder of the golden");
    std::fs::write(path, contents)
        .unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
}
