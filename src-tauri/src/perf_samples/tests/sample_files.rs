use tempfile::TempDir;

/// The sample file's folder does not exist yet, which is what makes the code that creates
/// it observable. The guard owns the temp root, so hold it for the whole test.
pub(super) fn scratch() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("trunk-perf").join("samples.jsonl");

    (dir, path)
}
