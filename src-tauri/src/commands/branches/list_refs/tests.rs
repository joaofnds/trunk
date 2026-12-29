use trunk_git::commit_id::CommitId;
use trunk_git::remote_name::RemoteName;

use super::*;

#[test]
fn a_remote_branch_is_listed_under_its_remote_by_its_name_there() {
    let refs = Refs {
        remote: vec![RemoteTrackingBranch {
            short_name: "my/fork/topic".to_owned(),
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
fn a_detached_head_is_answered_with_the_commit_it_is_on_and_no_branch() {
    let commit = CommitId::repeating('a');
    let refs = Refs {
        head: Head::Detached(commit),
        ..Refs::default()
    };

    let answer = RefsResponse::from(refs);

    assert_eq!(
        (answer.head_branch, answer.detached_head),
        (None, Some(commit))
    );
}

#[test]
fn a_head_on_a_branch_is_answered_with_its_name_before_the_branch_has_a_commit() {
    let main: BranchName = "main".parse().unwrap();
    let refs = Refs {
        head: Head::Branch(main.clone()),
        ..Refs::default()
    };

    let answer = RefsResponse::from(refs);

    assert_eq!(
        (answer.head_branch, answer.detached_head),
        (Some(main), None)
    );
}
