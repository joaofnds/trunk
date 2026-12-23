use super::fixtures::{FetchFixture, Gate, HttpRemote};
use crate::error::Code;

// A remote that asks for a sign in is left to the user's git, so no credential of theirs
// passes through this fetch.

#[track_caller]
fn assert_refused_without_a_trace(fixture: &FetchFixture) {
    let outcome = fixture.outcome();

    assert_eq!(outcome.result.unwrap_err().code, Code::UnsupportedTransport);
    assert!(!outcome.metadata_written);
    assert_eq!(fixture.metadata(), "");
    assert_eq!(fixture.fetched_main(), None);
}

mod a_public_remote {
    use super::*;

    #[test]
    fn is_fetched_without_asking_the_helper() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(fixture.first));
        assert!(!helper.was_asked());
    }

    #[test]
    fn at_an_ip_address_is_fetched_without_asking_the_helper() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&http.ip_url());
        let helper = fixture.credential_helper();

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(fixture.first));
        assert!(!helper.was_asked());
    }

    #[test]
    fn is_fetched_when_another_host_has_no_helper() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();
        fixture.configure("credential.http://unrelated.example.helper", "");

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(fixture.first));
        assert!(!helper.was_asked());
    }
}

mod a_remote_that_asks_for_a_sign_in {
    use super::*;

    #[test]
    fn is_refused_without_asking_the_helper() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::SignIn);
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert!(!http.requests().is_empty());
        assert_eq!(http.authorizations(), [""; 0]);
    }

    #[test]
    fn is_refused_at_an_ip_address() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::SignIn);
        fixture.move_remote_to(&http.ip_url());
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert_eq!(http.authorizations(), [""; 0]);
    }

    #[test]
    fn is_refused_when_its_host_has_no_helper() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::SignIn);
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();
        fixture.configure("credential.http://localhost.helper", "");

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert_eq!(http.authorizations(), [""; 0]);
    }

    #[test]
    fn never_sees_a_configured_user_name() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::SignIn);
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();
        fixture.configure("credential.username", "fetcher\nhost=victim.example");

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert_eq!(http.authorizations(), [""; 0]);
    }
}

mod a_url_with_a_user_in_it {
    use super::*;

    #[test]
    fn is_refused_before_the_remote_is_reached() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        let port = http.address().port();
        fixture.move_remote_to(&format!(
            "http://fetcher:dummy-secret@localhost:{port}/remote.git"
        ));
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert_eq!(http.requests().len(), 0);
    }

    /// The newline would add a host of the URL's choosing to what the helper is asked.
    #[test]
    fn is_refused_when_the_user_hides_a_newline() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&format!(
            "http://fetcher%0Ahost=victim.example@{}/remote.git",
            http.address()
        ));
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert_eq!(http.requests().len(), 0);
    }
}

mod a_redirect {
    use super::*;

    #[track_caller]
    fn assert_never_followed_with_a_credential(host: &str) {
        let fixture = FetchFixture::new();
        let destination = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        let port = destination.address().port();
        let origin = HttpRemote::new(
            &fixture.remote,
            fixture.first,
            Gate::SignInThenRedirect {
                location: format!(
                    "http://{host}:{port}/remote.git/info/refs?service=git-upload-pack"
                ),
            },
        );
        fixture.move_remote_to(&origin.url());
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert_eq!(origin.authorizations(), [""; 0]);
        assert_eq!(destination.requests().len(), 0);
    }

    #[test]
    fn to_another_host_carries_no_credential() {
        assert_never_followed_with_a_credential("127.0.0.1");
    }

    #[test]
    fn to_another_port_carries_no_credential() {
        assert_never_followed_with_a_credential("localhost");
    }

    /// libgit2 tries the user the redirect names with an empty password before it asks for
    /// one.
    #[test]
    fn that_names_a_user_never_brings_out_the_password() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(
            &fixture.remote,
            fixture.first,
            Gate::RedirectThenSignIn {
                username: "fetcher",
            },
        );
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        let without_a_password = "Basic ZmV0Y2hlcjo=";
        assert!(!helper.was_asked());
        assert!(http.requests().len() >= 2);
        assert!(
            http.authorizations()
                .iter()
                .all(|it| it == without_a_password),
            "{:?}",
            http.authorizations()
        );
    }

    #[test]
    fn that_hides_a_newline_in_the_user_never_reaches_the_helper() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(
            &fixture.remote,
            fixture.first,
            Gate::RedirectThenSignIn {
                username: "fetcher%0Ahost=victim.example",
            },
        );
        fixture.move_remote_to(&http.url());
        let helper = fixture.credential_helper();

        assert_refused_without_a_trace(&fixture);

        assert!(!helper.was_asked());
        assert!(http.requests().len() >= 2);
    }
}

mod a_header_set_for_every_host {
    use super::*;

    #[test]
    fn is_refused_before_the_remote_is_reached() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&http.url());
        fixture.configure("http.extraheader", "Authorization: Bearer dummy-header");

        assert_refused_without_a_trace(&fixture);

        assert_eq!(http.requests().len(), 0);
    }

    #[test]
    fn is_never_sent_once_a_later_setting_clears_it() {
        let fixture = FetchFixture::new();
        let http = HttpRemote::new(&fixture.remote, fixture.first, Gate::Open);
        fixture.move_remote_to(&http.url());
        fixture.configure("http.extraheader", "Authorization: Bearer stale");
        fixture
            .local
            .config()
            .unwrap()
            .set_multivar("http.extraheader", "^$", "")
            .unwrap();

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(fixture.first));
        assert_eq!(http.authorizations(), [""; 0]);
    }
}
