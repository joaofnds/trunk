use std::path::Path;

/// Set by `just command-types`, never by an ordinary test recipe.
const WRITE_VAR: &str = "TRUNK_WRITE_COMMAND_TYPES";

#[expect(
    clippy::disallowed_methods,
    reason = "`just command-types` asks for the files through it"
)]
fn write_requested() -> bool {
    std::env::var_os(WRITE_VAR).is_some()
}

pub(super) struct GeneratedFile {
    pub(super) name: &'static str,
    pub(super) contents: String,
}

impl GeneratedFile {
    pub(super) fn assert_is_current(&self) {
        let Self { name, contents } = self;
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/lib")
            .join(name);
        if write_requested() {
            std::fs::write(&path, contents).unwrap();
        }

        assert!(
            std::fs::read_to_string(&path).unwrap() == *contents,
            "src/lib/{name} no longer matches the Rust types: run `just command-types` and fix what stops compiling"
        );
    }
}
