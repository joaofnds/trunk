use std::collections::BTreeMap;

use super::{Answered, SshAddress, resolve_ssh, ssh_settings};
use crate::error::Code;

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
    let settings = ssh_settings(
        &address,
        Answered {
            effective: &config,
            defaults: &BTreeMap::new(),
        },
        Some(directory.path()),
    )
    .unwrap();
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

            assert_eq!(error.code, Code::UnsupportedTransport);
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
    let settings = ssh_settings(
        &address,
        Answered {
            effective: &effective,
            defaults: &defaults,
        },
        Some(directory.path()),
    )
    .unwrap();
    assert_eq!(settings.url, "ssh://git@127.0.0.1:22/absolute/repo.git");
    assert!(settings.use_agent);
    effective.insert("proxyjump".into(), vec!["jump.example".into()]);
    assert_eq!(
        ssh_settings(
            &address,
            Answered {
                effective: &effective,
                defaults: &defaults
            },
            Some(directory.path())
        )
        .unwrap_err()
        .code,
        Code::UnsupportedTransport
    );
}

mod with_this_ssh_configuration {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use super::super::{Answered, SshAddress, SshSettings, ssh_settings};
    use crate::error::{Code, TrunkError};

    const HOME: &str = "/nonexistent/home";

    fn resolved(url: &str, changes: &[(&str, &str)]) -> Result<SshSettings, TrunkError> {
        let mut effective = BTreeMap::from([
            ("user".to_owned(), vec!["git".to_owned()]),
            ("hostname".to_owned(), vec!["host".to_owned()]),
        ]);
        for (key, value) in changes {
            effective.insert((*key).to_owned(), vec![(*value).to_owned()]);
        }
        effective.retain(|_, values| values != &[""]);
        let address = SshAddress::parse(url).unwrap().unwrap();

        ssh_settings(
            &address,
            Answered {
                effective: &effective,
                defaults: &BTreeMap::new(),
            },
            Some(Path::new(HOME)),
        )
    }

    macro_rules! refuses {
        ($($name:ident: $key:literal = $value:literal => $message:literal,)+) => {$(
            #[test]
            fn $name() {
                let error = resolved("ssh://host/repo.git", &[($key, $value)]).unwrap_err();

                assert_eq!(error.code, Code::UnsupportedTransport);
                assert_eq!(error.message, $message);
            }
        )+};
    }

    refuses! {
        refuses_a_proxy_command: "proxycommand" = "nc %h %p" =>
            "SSH ProxyJump, ProxyCommand, host-key aliases, or revocation files require a manual fetch",
        refuses_ciphers_that_are_not_the_default_ones: "ciphers" = "aes128-ctr" =>
            "custom SSH trust, algorithm, or hostname-canonicalization policy requires a manual fetch",
        refuses_a_host_key_check_through_dns: "verifyhostkeydns" = "yes" =>
            "custom SSH trust, algorithm, or hostname-canonicalization policy requires a manual fetch",
        refuses_an_identity_agent_of_its_own: "identityagent" = "/tmp/agent.sock" =>
            "a custom SSH IdentityAgent requires a manual fetch",
        refuses_an_identity_path_only_ssh_can_expand: "identityfile" = "%d/key" =>
            "unresolved SSH IdentityFile expansion requires a manual fetch",
        refuses_to_guess_a_missing_username: "user" = "" =>
            "SSH configuration did not provide a username",
        refuses_to_guess_a_missing_hostname: "hostname" = "" =>
            "SSH configuration did not provide a hostname",
        refuses_a_port_that_is_not_one: "port" = "0" => "invalid effective SSH address",
        refuses_a_hostname_ssh_would_read_as_an_option: "hostname" = "-oX=y" =>
            "invalid effective SSH address",
    }

    #[test]
    fn refuses_a_second_file_of_known_hosts() {
        let directory = tempfile::tempdir().unwrap();
        let known_hosts = directory.path().join("more_known_hosts");
        std::fs::write(&known_hosts, "").unwrap();
        let known_hosts = BTreeMap::from([(
            "userknownhostsfile".to_owned(),
            vec![known_hosts.to_str().unwrap().to_owned()],
        )]);
        let address = SshAddress::parse("ssh://host/repo.git").unwrap().unwrap();

        let error = ssh_settings(
            &address,
            Answered {
                effective: &known_hosts,
                defaults: &known_hosts,
            },
            None,
        )
        .unwrap_err();

        assert_eq!(
            error.message,
            "additional SSH known-host files require a manual fetch"
        );
    }

    #[test]
    fn puts_an_ipv6_hostname_in_brackets() {
        let settings = resolved("ssh://host/repo.git", &[("hostname", "::1")]).unwrap();

        assert_eq!(settings.url, "ssh://git@[::1]:22/repo.git");
    }

    #[test]
    fn offers_no_identity_when_the_configuration_says_none() {
        let settings = resolved("ssh://host/repo.git", &[("identityfile", "none")]).unwrap();

        assert_eq!(settings.identities, Vec::<PathBuf>::new());
    }

    #[test]
    fn leaves_the_agent_alone_when_the_configuration_says_none() {
        let settings = resolved("ssh://host/repo.git", &[("identityagent", "none")]).unwrap();

        assert!(!settings.use_agent);
    }
}
