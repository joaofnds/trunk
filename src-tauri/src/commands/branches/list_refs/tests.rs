use trunk_git::commit_id::CommitId;
use trunk_git::remote_name::RemoteName;

use super::*;

#[test]
fn a_remote_branch_is_listed_under_its_remote_by_its_name_there() {
    let refs = Refs {
        remote: vec![RemoteTrackingBranch {
            name: "my/fork/topic".to_owned(),
            remote: Some(RemoteName("my/fork".to_owned())),
            tip: None,
        }],
        ..Refs::default()
    };

    let answer = RefsResponse::from(refs);

    assert_eq!(
        answer.remote,
        [RemoteBranchInfo {
            name: "my/fork/topic".to_owned(),
            remote: Some("my/fork".to_owned()),
            name_in_remote: "topic".to_owned(),
        }]
    );
}

#[test]
fn a_detached_head_is_answered_with_the_commit_it_is_on() {
    let commit = CommitId::repeating('a');
    let refs = Refs {
        head: Head::Detached(commit),
        ..Refs::default()
    };

    let answer = RefsResponse::from(refs);

    assert_eq!(answer.detached_head, Some(commit));
}

#[test]
fn a_head_on_a_branch_is_answered_with_no_detached_commit() {
    let refs = Refs {
        head: Head::Branch("main".parse().unwrap()),
        ..Refs::default()
    };

    let answer = RefsResponse::from(refs);

    assert_eq!(answer.detached_head, None);
}
