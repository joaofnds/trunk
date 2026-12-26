use crate::machines::folder::{Entry, Folder};

pub(super) fn entry(path: &str, modified: u64) -> Entry {
    Entry {
        name: format!("tailnet://m5p{path}"),
        path: path.into(),
        repository: false,
        hidden: false,
        modified,
    }
}

pub(super) fn entries_and_dropped(folder: Folder) -> (Vec<Entry>, usize) {
    let Folder::Listed {
        entries, dropped, ..
    } = folder
    else {
        panic!("expected a listed folder, got {folder:?}");
    };

    (entries, dropped)
}
