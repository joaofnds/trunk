use git2::Oid;
use serde_json::Value;

pub fn rows(graph: &Value) -> &[Value] {
    graph["commits"].as_array().unwrap()
}

pub fn row(graph: &Value, oid: Oid) -> &Value {
    rows(graph)
        .iter()
        .find(|row| row["oid"] == oid.to_string())
        .unwrap()
}

pub fn has_stash(graph: &Value, stash: Oid) -> bool {
    row(graph, stash)["is_stash"] == true
}

pub fn head_oid(graph: &Value) -> &str {
    rows(graph)
        .iter()
        .find(|row| row["is_head"] == true)
        .unwrap()["oid"]
        .as_str()
        .unwrap()
}

pub fn has_ref(graph: &Value, name: &str) -> bool {
    refs(graph).any(|reference| reference["name"] == name)
}

pub fn refs(graph: &Value) -> impl Iterator<Item = &Value> {
    rows(graph)
        .iter()
        .flat_map(|row| row["refs"].as_array().unwrap())
}
