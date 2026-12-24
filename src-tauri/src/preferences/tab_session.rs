use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use super::{Preferences, write};

pub(super) const OPEN_TABS: &str = "open_tabs";
pub(super) const ACTIVE_TAB_ID: &str = "active_tab_id";
const TAB_GROUPS: &str = "tab_groups";

/// The tabs a mounting window restores, and the writer it saves them as from then on.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TabSession {
    pub(super) writer: u64,
    #[ts(type = "unknown")]
    pub(super) tabs: Option<Value>,
    #[ts(type = "unknown")]
    pub(super) tab_groups: Option<Value>,
    #[ts(type = "unknown")]
    pub(super) active_tab_id: Option<Value>,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TabSave {
    pub(super) writer: u64,
    pub(super) revision: u64,
    #[ts(type = "unknown")]
    pub(super) tabs: Value,
    #[ts(type = "unknown")]
    pub(super) tab_groups: Value,
    pub(super) active_tab_id: String,
}

/// Which windows may save the tabs, and the latest save one of them asked for.
#[derive(Default)]
pub(super) struct TabWriters {
    issued: u64,
    last_save: (u64, u64),
}

impl TabWriters {
    const fn issue(&mut self) -> u64 {
        self.issued += 1;
        self.issued
    }

    /// Whether `save` is still to be written: a later save of the same writer makes it
    /// late, and it is remembered as the latest from here on, even if its disk write
    /// fails, so a late command from an earlier choice cannot replace the last
    /// successful snapshot.
    fn admit(&mut self, save: &TabSave) -> Result<bool, TrunkError> {
        // Reads can finish from a disposed mount. Only a newer writer's first
        // save makes an older writer stale.
        if save.writer == 0 || save.writer > self.issued || save.writer < self.last_save.0 {
            return Err(TrunkError::new(
                Code::TabSessionReplaced,
                "The tab session has changed",
            ));
        }

        let asked = (save.writer, save.revision);
        let is_latest = asked > self.last_save;
        self.last_save = self.last_save.max(asked);
        Ok(is_latest)
    }
}

impl Preferences {
    /// The saved tabs, their groups and the active tab, with a new writer ID.
    ///
    /// # Errors
    ///
    /// As [`Preferences::get`].
    ///
    /// # Panics
    ///
    /// Panics when the preferences lock is poisoned.
    pub(crate) fn open_tabs(&self, data_dir: &Path) -> Result<TabSession, TrunkError> {
        let mut kept = self.0.lock().unwrap();
        let values = kept.values(data_dir)?;
        let tabs = values.get(OPEN_TABS).cloned();
        let tab_groups = values.get(TAB_GROUPS).cloned();
        let active_tab_id = values.get(ACTIVE_TAB_ID).cloned();
        let writer = kept.tab_writers.issue();
        drop(kept);

        Ok(TabSession {
            writer,
            tabs,
            tab_groups,
            active_tab_id,
        })
    }

    pub(crate) fn save_tabs(&self, data_dir: &Path, save: TabSave) -> Result<(), TrunkError> {
        let mut kept = self.0.lock().unwrap();
        if !kept.tab_writers.admit(&save)? {
            return Ok(());
        }

        let written = write(
            data_dir,
            kept.values(data_dir)?,
            [
                (OPEN_TABS.to_owned(), save.tabs),
                (TAB_GROUPS.to_owned(), save.tab_groups),
                (ACTIVE_TAB_ID.to_owned(), Value::String(save.active_tab_id)),
            ],
        );
        drop(kept);

        written
    }
}
