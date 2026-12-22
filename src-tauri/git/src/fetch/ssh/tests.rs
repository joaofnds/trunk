use std::collections::BTreeMap;

use super::{SshAddress, resolve_ssh, ssh_settings};

#[test]
fn resolved_ssh_settings_preserve_relative_paths_and_configured_identities() {
    let directory = tempfile::tempdir().unwrap();
    let config = BTreeMap::from([
        ("user".into(), vec!["fetcher".into()]),
        ("hostname".into(), vec!["127.0.0.1".into()]),
        ("port".into(), vec!["2222".into()]),
        (
            "identityfile".into(),
            vec!["~/.ssh/first".into(), "~/.ssh/second".into()],
        ),
        ("identitiesonly".into(), vec!["yes".into()]),
    ]);
    let address = SshAddress::parse("git@fixture:relative/repo.git")
        .unwrap()
        .unwrap();
    let settings =
        ssh_settings(&address, &config, &BTreeMap::new(), Some(directory.path())).unwrap();
    assert_eq!(settings.url, "[fetcher@127.0.0.1:2222]:relative/repo.git");
    assert_eq!(settings.username, "fetcher");
    assert_eq!(
        settings.identities,
        vec![
            directory.path().join(".ssh/first"),
            directory.path().join(".ssh/second")
        ]
    );
    assert!(!settings.use_agent);
}

macro_rules! refuses_a_configured_ssh_program {
    ($($name:ident: $key:literal,)+) => {$(
        #[test]
        fn $name() {
            let directory = tempfile::tempdir().unwrap();
            let mut config = git2::Config::open(&directory.path().join("config")).unwrap();
            config.set_str($key, "custom").unwrap();
            let address = SshAddress::parse("ssh://git@fixture/repo.git")
                .unwrap()
                .unwrap();

            let error = resolve_ssh(&config.snapshot().unwrap(), &address).unwrap_err();

            assert_eq!(error.code, "unsupported_transport");
        }
    )+};
}

refuses_a_configured_ssh_program! {
    a_configured_ssh_command_needs_a_manual_fetch: "core.sshCommand",
    a_configured_ssh_variant_needs_a_manual_fetch: "ssh.variant",
}

#[test]
fn resolved_ssh_policy_accepts_algorithm_reordering_and_refuses_proxyjump() {
    let directory = tempfile::tempdir().unwrap();
    let mut effective = BTreeMap::from([
        ("user".into(), vec!["git".into()]),
        ("hostname".into(), vec!["127.0.0.1".into()]),
        ("ciphers".into(), vec!["second,first".into()]),
    ]);
    let defaults = BTreeMap::from([("ciphers".into(), vec!["first,second".into()])]);
    let address = SshAddress::parse("ssh://git@fixture/absolute/repo.git")
        .unwrap()
        .unwrap();
    let settings = ssh_settings(&address, &effective, &defaults, Some(directory.path())).unwrap();
    assert_eq!(settings.url, "ssh://git@127.0.0.1:22/absolute/repo.git");
    assert!(settings.use_agent);
    effective.insert("proxyjump".into(), vec!["jump.example".into()]);
    assert_eq!(
        ssh_settings(&address, &effective, &defaults, Some(directory.path()))
            .unwrap_err()
            .code,
        "unsupported_transport"
    );
}
