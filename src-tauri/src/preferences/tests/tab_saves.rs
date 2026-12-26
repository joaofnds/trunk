use serde_json::{Value, json};

use crate::preferences::tab_session::TabSave;

pub(super) fn save(writer: u64, revision: u64, tabs: Value, active_tab_id: String) -> TabSave {
    TabSave {
        writer,
        revision,
        tabs,
        tab_groups: json!({ "groups": [] }),
        active_tab_id,
    }
}
