#[cfg(any(feature = "test-util", target_os = "macos"))]
use printed_records::named;
#[cfg(feature = "test-util")]
use printed_records::{printed_records, this_macs};

use super::*;

#[cfg(feature = "test-util")]
#[tokio::test]
async fn a_test_names_the_records_read_in_place_of_dscl() {
    let printed = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(printed.path(), printed_records(&this_macs())).unwrap();
    let directory = Directory::from_environment(|name| {
        (name == "TRUNK_ACCOUNTS").then(|| printed.path().display().to_string())
    });

    let signs_in = directory.signs_in(std::future::pending()).await.unwrap();

    assert_eq!(named(&signs_in.accounts), ["joaofnds"]);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn the_account_running_this_test_counts_on_this_mac() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the account running this test is the one dscl has to know"
    )]
    let me = std::env::var("USER").unwrap();

    let signs_in = Directory::Dscl
        .signs_in(std::future::pending())
        .await
        .unwrap();

    assert!(
        named(&signs_in.accounts).contains(&me.as_str()),
        "{signs_in:?}"
    );
}

#[tokio::test]
async fn accounts_dscl_has_not_listed_when_the_deadline_passes_are_not_counted() {
    let error = Directory::Dscl
        .signs_in(std::future::ready(()))
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "macOS did not list its accounts in time");
}
