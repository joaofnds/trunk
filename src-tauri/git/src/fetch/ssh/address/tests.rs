use super::SshAddress;
use crate::error::Code;

fn address(
    username: Option<&str>,
    hostname: &str,
    port: Option<&str>,
    path: &str,
    scp: bool,
) -> SshAddress {
    SshAddress {
        username: username.map(str::to_owned),
        hostname: hostname.to_owned(),
        port: port.map(str::to_owned),
        path: path.to_owned(),
        scp,
    }
}

macro_rules! reads {
    ($($name:ident: $url:literal => $expected:expr,)+) => {$(
        #[test]
        fn $name() {
            assert_eq!(SshAddress::parse($url).unwrap(), Some($expected));
        }
    )+};
}

macro_rules! is_not_ssh {
    ($($name:ident: $url:literal,)+) => {$(
        #[test]
        fn $name() {
            assert_eq!(SshAddress::parse($url).unwrap(), None);
        }
    )+};
}

macro_rules! needs_a_manual_fetch {
    ($($name:ident: $url:literal => $message:literal,)+) => {$(
        #[test]
        fn $name() {
            let error = SshAddress::parse($url).unwrap_err();

            assert_eq!(error.code, Code::UnsupportedTransport);
            assert_eq!(error.message, $message);
        }
    )+};
}

reads! {
    a_url_with_only_a_host: "ssh://host/repo.git" => address(None, "host", None, "/repo.git", false),
    a_url_with_a_username_and_a_port:
        "ssh://git@host:2222/team/repo.git" => address(Some("git"), "host", Some("2222"), "/team/repo.git", false),
    a_url_with_an_ipv6_host: "ssh://git@[::1]/repo.git" => address(Some("git"), "::1", None, "/repo.git", false),
    a_url_with_an_ipv6_host_and_a_port:
        "ssh://[::1]:2222/repo.git" => address(None, "::1", Some("2222"), "/repo.git", false),
    a_scp_address: "git@host:team/repo.git" => address(Some("git"), "host", None, "team/repo.git", true),
    a_scp_address_with_an_absolute_path: "host:/srv/repo.git" => address(None, "host", None, "/srv/repo.git", true),
    a_scp_address_with_an_ipv6_host: "git@[::1]:repo.git" => address(Some("git"), "::1", None, "repo.git", true),
    a_scp_address_with_a_port: "[host:2222]:repo.git" => address(None, "host", Some("2222"), "repo.git", true),
    a_scp_address_with_a_username_before_its_brackets:
        "git@[host:2222]:repo.git" => address(Some("git"), "host", Some("2222"), "repo.git", true),
    a_scp_address_with_a_username_inside_its_brackets:
        "[git@host:2222]:repo.git" => address(Some("git"), "host", Some("2222"), "repo.git", true),
    a_scp_address_with_an_ipv6_host_and_a_username_in_brackets:
        "[git@::1]:repo.git" => address(Some("git"), "::1", None, "repo.git", true),
}

is_not_ssh! {
    another_scheme: "https://host/repo.git",
    an_absolute_path: "/srv/repo:v2.git",
    a_path_below_this_folder: "./repo:v2.git",
    a_path_above_this_folder: "../repo:v2.git",
    a_path_with_a_slash_before_its_colon: "team/repo:v2.git",
    a_name_with_no_colon: "repo.git",
}

needs_a_manual_fetch! {
    a_url_with_no_path: "ssh://host" => "SSH URL has no repository path",
    a_username_that_carries_a_password:
        "ssh://git:secret@host/repo.git" => "SSH URLs with embedded passwords or escaped usernames require a manual fetch",
    an_escaped_username:
        "ssh://git%40team@host/repo.git" => "SSH URLs with embedded passwords or escaped usernames require a manual fetch",
    an_unclosed_bracket: "ssh://[::1/repo.git" => "invalid SSH host syntax",
    an_empty_host: "ssh://git@/repo.git" => "invalid SSH hostname",
    a_host_that_ssh_would_read_as_an_option: "ssh://-oProxyCommand=x/repo.git" => "invalid SSH hostname",
    a_host_with_a_space_in_it: "ssh://a b/repo.git" => "invalid SSH hostname",
}
