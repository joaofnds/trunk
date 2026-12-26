use crate::remote_driver::RemoteDriver;

pub(super) fn refs_in_graph(remote: &RemoteDriver<'_>) -> Vec<String> {
    remote
        .cached_graph()
        .expect("the operation refreshes the cached graph")
        .layout()
        .commits
        .iter()
        .flat_map(|commit| commit.refs.iter().map(|label| label.name.clone()))
        .collect()
}
