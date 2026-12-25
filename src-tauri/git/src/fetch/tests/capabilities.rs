use super::fixtures::{FetchFixture, Gate, HttpRemote};
use crate::error::Code;
use crate::fetch::http::validate_http_headers;
use crate::fetch::preflight;
use crate::test_repo::add_to_config;
use std::fs;

// What the native fetch cannot do as the user's git would is refused, so the caller can hand
// it to git.

#[track_caller]
fn assert_left_to_git(fixture: &FetchFixture) {
    assert_eq!(fixture.refusal(), Code::UnsupportedTransport);
    assert_eq!(fixture.fetched_main(), None);
    assert_eq!(fixture.local_ref("refs/tags/v1"), None);
}

#[test]
fn a_refspec_that_leaves_refs_out_is_left_to_git() {
    let fixture = FetchFixture::new();
    fixture.also_fetch("^refs/heads/private");

    assert_left_to_git(&fixture);
}

mod a_partial_clone {
    use super::*;

    #[test]
    fn is_left_to_git() {
        assert_a_promisor_written("promisor = true");
    }

    #[test]
    fn is_left_to_git_when_it_is_marked_with_another_word_for_true() {
        assert_a_promisor_written("promisor = yes");
    }

    #[test]
    fn is_left_to_git_when_the_mark_has_no_value() {
        assert_a_promisor_written("promisor");
    }

    #[track_caller]
    fn assert_a_promisor_written(line: &str) {
        let fixture = FetchFixture::new();
        add_to_config(&fixture.local, format!("[remote \"origin\"]\n\t{line}\n"));

        assert_left_to_git(&fixture);
    }
}

mod a_setting_with_no_value {
    use super::*;

    #[test]
    fn does_not_stop_the_fetch() {
        let fixture = FetchFixture::new();
        add_to_config(&fixture.local, "[credential]\n\tuseHttpPath\n");

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(fixture.first));
    }

    #[test]
    fn does_not_stop_the_check_before_a_fetch() {
        let fixture = FetchFixture::new();
        add_to_config(&fixture.local, "[credential]\n\tuseHttpPath\n");

        let preflight = preflight(fixture.local.workdir().unwrap()).unwrap();

        assert_eq!(preflight.remotes[0].0, "origin");
    }

    #[test]
    fn turns_certificate_checks_on() {
        let fixture = FetchFixture::new();
        add_to_config(&fixture.local, "[http]\n\tsslVerify\n");
        let config = fixture.local.config().unwrap();

        validate_http_headers(&config, "https://example.invalid/repo.git").unwrap();
    }
}

mod submodules {
    use super::*;

    #[test]
    fn are_left_to_git_when_nothing_says_not_to_fetch_them() {
        let fixture = FetchFixture::new();
        fixture.configure("submodule.nested.url", "../nested.git");

        assert_left_to_git(&fixture);
    }

    #[test]
    fn are_never_looked_for_when_they_are_not_to_be_fetched() {
        let fixture = FetchFixture::new();
        fixture.configure("fetch.recurseSubmodules", "false");
        let worktree = fixture.local.workdir().unwrap();
        fs::write(worktree.join(".gitmodules"), b"not a config\n").unwrap();

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(fixture.first));
    }
}

mod a_shallow_repository {
    use super::*;

    #[test]
    fn is_left_to_git() {
        let fixture = FetchFixture::new();
        fixture.make_shallow();

        assert_left_to_git(&fixture);
    }

    #[test]
    fn is_left_to_git_before_the_remote_is_reached() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&http.url());
        fixture.make_shallow();

        assert_left_to_git(&fixture);

        assert_eq!(http.requests().len(), 0);
    }
}

mod a_setting_for_one_host {
    use super::*;

    #[test]
    fn about_its_certificate_is_left_to_git() {
        let fixture = FetchFixture::new();
        fixture.configure("http.https://127.0.0.1:1/.sslVerify", "false");
        let config = fixture.local.config().unwrap();

        let error = validate_http_headers(&config, "https://127.0.0.1:1/repo.git").unwrap_err();

        assert_eq!(error.code, Code::UnsupportedTransport);
    }

    #[test]
    fn about_its_headers_is_left_to_git_when_the_url_names_a_user() {
        let fixture = FetchFixture::new();
        fixture.configure("http.https://127.0.0.1:1/.extraHeader", "X-Fixture: true");
        let config = fixture.local.config().unwrap();

        let error =
            validate_http_headers(&config, "https://fetcher@127.0.0.1:1/repo.git").unwrap_err();

        assert_eq!(error.code, Code::UnsupportedTransport);
    }
}

mod a_proxy {
    use super::*;

    #[test]
    fn for_plain_http_is_left_to_git_before_it_is_reached() {
        let fixture = FetchFixture::new();
        let proxy = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to("http://upstream.invalid/remote.git");
        fixture.configure(
            "remote.origin.proxy",
            &format!("http://{}", proxy.address()),
        );

        assert_left_to_git(&fixture);

        assert_eq!(proxy.requests().len(), 0);
    }

    #[test]
    fn for_https_is_asked_to_connect() {
        let fixture = FetchFixture::new();
        let proxy = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to("https://upstream.invalid/remote.git");
        fixture.configure(
            "remote.origin.proxy",
            &format!("http://{}", proxy.address()),
        );

        let refusal = fixture.refusal();

        assert_ne!(refusal, Code::UnsupportedTransport);
        let methods: Vec<_> = proxy.requests().into_iter().map(|it| it.method).collect();
        assert_eq!(methods, ["CONNECT"]);
        assert_eq!(fixture.fetched_main(), None);
    }
}
