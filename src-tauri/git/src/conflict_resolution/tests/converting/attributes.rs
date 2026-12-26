use crate::test_repo::TestRepository;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

pub(super) fn with_the_attribute(attribute: &str) -> TestRepository {
    let repository = merge_stopped_on_a_conflict();
    repository.write(".gitattributes", format!("file.txt {attribute}\n"));

    repository
}

pub(super) fn cleaned_by(command: &str) -> TestRepository {
    let repository = with_the_attribute("filter=chosen");
    repository.set_config(&[
        ("filter.chosen.clean", command),
        ("filter.chosen.required", "true"),
    ]);

    repository
}
