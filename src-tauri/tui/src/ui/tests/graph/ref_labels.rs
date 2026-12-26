use serde::Deserialize;
use trunk_git::graph_layout::{RefLabel, RefType};

pub(super) fn label(short_name: &str, ref_type: RefType) -> RefLabel {
    RefLabel {
        name: String::new(),
        short_name: short_name.to_owned(),
        ref_type,
        is_head: false,
        color_index: 0,
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct RefOrderCase {
    pub(super) refs: Vec<CaseRef>,
    pub(super) order: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CaseRef {
    pub(super) name: String,
    pub(super) r#type: RefType,
    pub(super) is_head: bool,
}
