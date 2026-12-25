use serde_json::{Map, Value};

pub struct Question<'a> {
    pub machine: &'a str,
    pub command: &'a str,
    pub arguments: Map<String, Value>,
}
