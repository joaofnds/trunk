use super::user_name;
use crate::test_repo::TestRepository;

#[test]
fn the_user_is_called_what_the_configuration_says() {
    let repository = TestRepository::new_empty();
    repository.set_config(&[("user.name", "Ada Lovelace")]);

    assert_eq!(
        user_name(&repository.repo()).unwrap().as_deref(),
        Some("Ada Lovelace")
    );
}
