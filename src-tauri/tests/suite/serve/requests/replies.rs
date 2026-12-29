use serde_json::Value;

pub(super) fn ids_answered_ok(messages: &[Value]) -> Vec<u64> {
    let answered = messages.iter().filter(|m| m.get("ok").is_some());
    let mut ids: Vec<u64> = answered.filter_map(|m| m["id"].as_u64()).collect();
    ids.sort_unstable();

    ids
}
