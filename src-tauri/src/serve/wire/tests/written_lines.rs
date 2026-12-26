use serde_json::Value;

pub(super) fn parsed(line: &str) -> Value {
    serde_json::from_str(line).unwrap()
}

pub(super) fn arguments(value: Value) -> serde_json::Map<String, Value> {
    value.as_object().unwrap().clone()
}
