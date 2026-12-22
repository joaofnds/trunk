use super::RemoteProxy;

macro_rules! reads_the_remote_proxy_setting {
    ($($name:ident: $value:literal => $expected:expr,)+) => {$(
        #[test]
        fn $name() {
            let directory = tempfile::tempdir().unwrap();
            let mut config = git2::Config::open(&directory.path().join("config")).unwrap();
            config.set_str("remote.origin.proxy", $value).unwrap();
            let snapshot = config.snapshot().unwrap();

            let proxy = RemoteProxy::of(&snapshot, "origin");

            assert_eq!(proxy, $expected);
        }
    )+};
}

reads_the_remote_proxy_setting! {
    a_remote_proxy_url_routes_the_remote_through_that_proxy:
        "http://proxy.invalid:3128" => RemoteProxy::Through("http://proxy.invalid:3128"),
    an_empty_remote_proxy_disables_proxying_for_the_remote: "" => RemoteProxy::Disabled,
}

#[test]
fn a_remote_with_no_proxy_of_its_own_leaves_the_choice_to_http_proxy_and_the_environment() {
    let directory = tempfile::tempdir().unwrap();
    let mut config = git2::Config::open(&directory.path().join("config")).unwrap();
    config
        .set_str("remote.upstream.proxy", "http://proxy.invalid:3128")
        .unwrap();
    let snapshot = config.snapshot().unwrap();

    let proxy = RemoteProxy::of(&snapshot, "origin");

    assert_eq!(proxy, RemoteProxy::Unset);
}
