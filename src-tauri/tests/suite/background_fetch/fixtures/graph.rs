use git2::Oid;
use serde_json::Value;
use trunk_lib::state::GraphRevision;

pub(crate) fn revision_of(graph: &Value) -> GraphRevision {
    GraphRevision::numbered(graph["revision"].as_u64().unwrap())
}

pub(crate) fn rows(graph: &Value) -> &[Value] {
    graph["commits"].as_array().unwrap()
}

pub(crate) fn row(graph: &Value, oid: Oid) -> &Value {
    rows(graph)
        .iter()
        .find(|row| row["oid"] == oid.to_string())
        .unwrap()
}

pub(crate) fn has_stash(graph: &Value, stash: Oid) -> bool {
    row(graph, stash)["is_stash"] == true
}

pub(crate) fn head_oid(graph: &Value) -> &str {
    rows(graph)
        .iter()
        .find(|row| row["is_head"] == true)
        .unwrap()["oid"]
        .as_str()
        .unwrap()
}

pub(crate) fn has_ref(graph: &Value, name: &str) -> bool {
    refs(graph).any(|reference| reference["name"] == name)
}

pub(crate) fn refs(graph: &Value) -> impl Iterator<Item = &Value> {
    rows(graph)
        .iter()
        .flat_map(|row| row["refs"].as_array().unwrap())
}
