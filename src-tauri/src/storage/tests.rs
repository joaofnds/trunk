use tempfile::TempDir;

use super::*;

#[test]
fn a_second_quarantine_preserves_the_first_sidecar() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("trunk-prefs.json");

    fs::write(&path, "first").unwrap();
    quarantine_corrupt(&path).unwrap();
    fs::write(&path, "second").unwrap();
    quarantine_corrupt(&path).unwrap();

    let mut contents: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    contents.sort();
    assert_eq!(contents, vec!["first".to_string(), "second".to_string()]);
}
