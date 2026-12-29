use trunk_git::refs::{Refs, RemoteTrackingBranch};

use crate::app::tests::apps::refs_alone;
use crate::app::{App, Entry};

pub(super) fn remote_lines(branches: Vec<RemoteTrackingBranch>) -> Vec<String> {
    let refs = Refs {
        remote: branches,
        ..Refs::default()
    };
    let app = App::new("repo".to_owned(), refs_alone(refs));

    app.sidebar
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            Entry::Remote(remote) => Some(format!("{}:", remote.as_deref().unwrap_or("no remote"))),
            Entry::Ref { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
}
