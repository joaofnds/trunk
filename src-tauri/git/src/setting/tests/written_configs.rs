use git2::Config;

pub(super) fn written_in(folder: &tempfile::TempDir, lines: &str) -> Config {
    let file = folder.path().join("config");
    std::fs::write(&file, lines).unwrap();

    Config::open(&file).unwrap()
}
