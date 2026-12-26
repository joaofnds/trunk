use crate::serve::accounts::sign_ins::Account;

pub(super) fn owner() -> Account {
    Account {
        name: "ada".into(),
        uid: Some(501),
    }
}
