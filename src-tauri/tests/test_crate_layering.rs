//! The crates beneath the app stay free of what only the app may use.
//!
//! `trunk-git` and `trunk-review` are what the CLI runs on before any Tauri machinery
//! starts, so neither may depend on Tauri. Nor may `trunk-watch`, which trunk-tui
//! watches a repository with. `trunk-review` also renders the review document without
//! highlighting its code fences, so neither it nor `trunk-git`, which it builds
//! on, may depend on a highlighter. The compiler refuses a `use` of any
//! of these only while the crate's manifest does not declare it, and this suite is what
//! stops the manifest from declaring it. It also keeps the `test-util` features to test
//! builds.
use std::path::Path;
use std::process::Command;

/// What each workspace member's manifest declares, as `cargo metadata` prints it.
fn members() -> Vec<serde_json::Value> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .arg("--manifest-path")
        .arg(&manifest)
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");

    list(&metadata["packages"]).to_vec()
}

/// The packages `package` declares, as normal, build or dev dependencies, on any target.
fn declared_dependencies(package: &str) -> Vec<String> {
    let members = members();
    let found = members
        .iter()
        .find(|member| member["name"] == package)
        .unwrap_or_else(|| panic!("{package} is not a workspace member"));

    list(&found["dependencies"])
        .iter()
        .map(|dependency| text(&dependency["name"]).to_string())
        .collect()
}

/// Each dependency a shipped build of `member` compiles with `test-util` turned on.
fn shipped_dependencies_with_test_util(member: &serde_json::Value) -> Vec<String> {
    list(&member["dependencies"])
        .iter()
        .filter(|dependency| dependency["kind"] != "dev")
        .filter(|dependency| {
            list(&dependency["features"])
                .iter()
                .any(|f| f == "test-util")
        })
        .map(|dependency| format!("{} -> {}", text(&member["name"]), text(&dependency["name"])))
        .collect()
}

/// Each feature of `member`, `default` included, that turns `test-util` on in it or in a
/// dependency.
fn features_that_enable_test_util(member: &serde_json::Value) -> Vec<String> {
    member["features"]
        .as_object()
        .expect("a feature table")
        .iter()
        .filter(|(feature, _)| *feature != "test-util")
        .filter(|(_, enables)| {
            list(enables)
                .iter()
                .any(|enabled| text(enabled).rsplit('/').next() == Some("test-util"))
        })
        .map(|(feature, _)| format!("{}/{feature}", text(&member["name"])))
        .collect()
}

fn list(value: &serde_json::Value) -> &[serde_json::Value] {
    value.as_array().expect("a list")
}

fn text(value: &serde_json::Value) -> &str {
    value.as_str().expect("a string")
}

fn declared_with_prefix(package: &str, prefixes: &[&str]) -> Vec<String> {
    declared_dependencies(package)
        .into_iter()
        .filter(|name| prefixes.iter().any(|prefix| name.starts_with(prefix)))
        .collect()
}

macro_rules! depends_on_none_of {
    ($($name:ident: $package:literal declares none of $prefixes:expr;)*) => {$(
        #[test]
        fn $name() {
            let found = declared_with_prefix($package, $prefixes);

            assert!(found.is_empty(), "{} declares {found:?}", $package);
        }
    )*};
}

const TAURI: &[&str] = &["tauri"];
const HIGHLIGHTERS: &[&str] = &["syntect", "two-face"];

depends_on_none_of! {
    the_git_plumbing_depends_on_no_tauri_crate: "trunk-git" declares none of TAURI;
    the_git_plumbing_depends_on_no_highlighter: "trunk-git" declares none of HIGHLIGHTERS;
    the_review_domain_depends_on_no_tauri_crate: "trunk-review" declares none of TAURI;
    the_review_domain_depends_on_no_highlighter: "trunk-review" declares none of HIGHLIGHTERS;
    the_repository_watch_depends_on_no_tauri_crate: "trunk-watch" declares none of TAURI;
}

/// `test-util` compiles in what only tests may reach, a trust root the environment names
/// among it, so nothing a release builds may turn it on.
#[test]
fn no_shipped_dependency_turns_the_test_affordances_on() {
    let found: Vec<String> = members()
        .iter()
        .flat_map(shipped_dependencies_with_test_util)
        .collect();

    assert!(
        found.is_empty(),
        "declare these as dev-dependencies: {found:?}"
    );
}

#[test]
fn no_other_feature_turns_the_test_affordances_on() {
    let found: Vec<String> = members()
        .iter()
        .flat_map(features_that_enable_test_util)
        .collect();

    assert!(
        found.is_empty(),
        "these features enable test-util: {found:?}"
    );
}
