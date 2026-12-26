use tempfile::TempDir;

/// A private directory per call, so concurrent `cargo test` runs in one
/// working tree cannot append to or delete each other's sample file.
///
/// The sample file sits one level below the temp root, in a subdirectory
/// that does not exist yet: that missing parent is what makes the
/// directory-creating behaviour observable. The returned guard owns the
/// temp root, so hold it for the whole test.
pub(super) fn scratch() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("trunk-perf").join("samples.jsonl");
    (dir, path)
}
