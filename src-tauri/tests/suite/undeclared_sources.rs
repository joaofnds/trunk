mod declarations;

use std::path::{Path, PathBuf};

use crate::shipped_code::workspace_sources;
use declarations::undeclared;

#[test]
fn a_module_declares_every_source_that_starts_no_program() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources: Vec<(PathBuf, String)> = workspace_sources()
        .into_iter()
        .map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            (file.strip_prefix(manifest).unwrap().to_path_buf(), source)
        })
        .collect();

    let found = undeclared(&sources);

    assert!(
        found.is_empty(),
        "rustc compiles none of these and says nothing, so declare or delete them: {found:#?}"
    );
}

macro_rules! undeclared_among {
    ($($name:ident: $sources:expr => $found:expr;)*) => {$(
        #[test]
        fn $name() {
            let sources = $sources.map(|(file, source)| (PathBuf::from(file), source.to_owned()));

            let found = undeclared(&sources);

            let expected: [&str; _] = $found;
            assert_eq!(found, expected.map(Path::new));
        }
    )*};
}

undeclared_among! {
    a_file_no_module_names_is_found:
        [("src/lib.rs", "mod a;"), ("src/a.rs", ""), ("src/b.rs", "")] => ["src/b.rs"];
    a_file_named_only_from_another_folder_is_found:
        [("src/lib.rs", "mod a;"), ("src/a.rs", ""), ("src/b/a.rs", "")] => ["src/b/a.rs"];
    a_child_is_declared_by_the_file_its_folder_is_named_for:
        [("src/lib.rs", "mod a;"), ("src/a.rs", "mod b;"), ("src/a/b.rs", "")] => [];
    a_child_is_declared_by_the_mod_file_beside_it:
        [("src/lib.rs", "mod a;"), ("src/a/mod.rs", "mod b;"), ("src/a/b.rs", "")] => [];
    a_program_needs_no_declaration:
        [("tests/a.rs", ""), ("benches/b/main.rs", "")] => [];
    a_file_in_a_folder_of_unit_tests_is_found:
        [("src/lib.rs", ""), ("src/a/tests/b.rs", "")] => ["src/a/tests/b.rs"];
    a_file_named_by_its_path_is_declared:
        [("benches/graph.rs", r#"#[path = "../src/a.rs"] mod a;"#), ("src/a.rs", "")] => [];
    a_written_path_starts_beside_the_file_it_is_written_in:
        [
            ("src/lib.rs", "mod a;"),
            ("src/a.rs", r#"#[path = "b.rs"] mod c;"#),
            ("src/b.rs", ""),
        ] => [];
}
