use super::*;

fn open(paths: &[&str]) -> OpenRepositories {
    let paths = paths
        .iter()
        .map(|path| ((*path).to_owned(), None))
        .collect();

    OpenRepositories(Arc::new(Mutex::new(paths)))
}

#[test]
fn a_change_in_an_open_repository_names_it_as_the_window_does() {
    let open = open(&["/Users/ada/trunk"]);
    let reported = RepoChanged {
        paths: vec!["a.txt".into()],
        ..RepoChanged::whole_repo("/Users/ada/trunk".into())
    };

    let relayed = open.as_the_window_names_it("delta", reported.clone());

    assert_eq!(
        relayed,
        Some(RepoChanged {
            repo: "tailnet://delta/Users/ada/trunk".into(),
            ..reported
        })
    );
}

#[test]
fn a_change_in_a_repository_the_window_has_not_open_there_is_dropped() {
    let open = open(&["/Users/ada/trunk"]);
    let reported = RepoChanged::whole_repo("/Users/ada/other".into());

    assert_eq!(open.as_the_window_names_it("delta", reported), None);
}
