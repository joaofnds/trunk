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
