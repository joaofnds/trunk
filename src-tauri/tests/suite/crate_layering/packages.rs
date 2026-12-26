use std::path::Path;
use std::process::Command;

pub(super) fn members() -> Vec<serde_json::Value> {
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

pub(super) fn declared_with_prefix(package: &str, prefixes: &[&str]) -> Vec<String> {
    declared_dependencies(package)
        .into_iter()
        .filter(|name| prefixes.iter().any(|prefix| name.starts_with(prefix)))
        .collect()
}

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

pub(super) fn shipped_dependencies_with_test_util(member: &serde_json::Value) -> Vec<String> {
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

pub(super) fn features_that_enable_test_util(member: &serde_json::Value) -> Vec<String> {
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
