use trunk_lib::commands::branches::RemoteBranchInfo;

use crate::branches::checking_out_a_remote_branch::repo_with_remote_topic;

#[test]
fn lists_each_remote_branch_under_its_remote_by_its_name_there() {
    let ctx = repo_with_remote_topic("my/fork");

    let refs = ctx.list_refs().unwrap();

    assert_eq!(
        refs.remote,
        [RemoteBranchInfo {
            name: "my/fork/topic".to_owned(),
            remote: Some("my/fork".to_owned()),
            name_in_remote: "topic".to_owned(),
        }]
    );
}
