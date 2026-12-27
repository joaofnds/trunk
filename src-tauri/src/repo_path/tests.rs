use super::RepoPath;

#[test]
fn a_repository_not_open_is_named_without_its_location() {
    let refusal = RepoPath::from("/home/someone/code/trunk").not_open();

    assert_eq!(refusal.message, "Repository not open: trunk");
}

#[test]
fn a_repository_not_open_on_another_machine_is_named_without_its_location() {
    let refusal = RepoPath::from("tailnet://delta/code/trunk").not_open();

    assert_eq!(refusal.message, "Repository not open: trunk");
}

#[test]
fn a_path_with_no_final_component_names_itself() {
    let refusal = RepoPath::from("/").not_open();

    assert_eq!(refusal.message, "Repository not open: /");
}
