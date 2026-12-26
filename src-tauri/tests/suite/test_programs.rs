use std::path::Path;

#[test]
fn every_test_of_the_app_is_in_the_suite_or_runs_on_windows() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");

    let mut found: Vec<String> = std::fs::read_dir(tests)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    found.sort();

    assert_eq!(found, ["common", "suite", "windows"]);
}
