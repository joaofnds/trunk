use serde_json::Value;

pub fn head_oid(graph: &Value) -> &str {
    graph["commits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["is_head"] == true)
        .unwrap()["oid"]
        .as_str()
        .unwrap()
}

pub fn has_ref(graph: &Value, name: &str) -> bool {
    graph["commits"].as_array().unwrap().iter().any(|row| {
        row["refs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reference| reference["name"] == name)
    })
}
