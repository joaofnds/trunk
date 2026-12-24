use serde_json::{Map, Value};

/// A command about a machine itself, which acts on no repository there.
pub struct Question<'a> {
    pub machine: &'a str,
    pub command: &'a str,
    pub arguments: Map<String, Value>,
}
