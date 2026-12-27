use super::release_url;

mod admits {
    use super::release_url;

    #[test]
    fn a_file_of_a_release_of_this_repository() {
        let feed = "https://github.com/joaofnds/trunk/releases/latest/download/latest.json";

        assert_eq!(release_url(feed).unwrap().as_str(), feed);
    }

    #[test]
    fn a_file_on_the_host_that_serves_release_files() {
        let package =
            "https://release-assets.githubusercontent.com/release-asset/123/package?token=secret";

        assert_eq!(release_url(package).unwrap().as_str(), package);
    }

    #[test]
    fn a_file_on_the_older_host_of_release_files() {
        let package =
            "https://objects.githubusercontent.com/release-asset/123/package?token=secret";

        assert_eq!(release_url(package).unwrap().as_str(), package);
    }
}

mod rejects {
    use super::release_url;

    #[test]
    fn an_address_without_encryption() {
        assert!(release_url("http://github.com/joaofnds/trunk/releases/download/v1/a").is_err());
    }

    #[test]
    fn another_repository() {
        assert!(release_url("https://github.com/attacker/repo/releases/download/v1/a").is_err());
    }

    #[test]
    fn an_address_that_carries_a_password() {
        assert!(
            release_url("https://user:password@github.com/joaofnds/trunk/releases/download/v1/a")
                .is_err()
        );
    }

    #[test]
    fn another_port() {
        assert!(
            release_url("https://github.com:8443/joaofnds/trunk/releases/download/v1/a").is_err()
        );
    }

    #[test]
    fn an_address_with_a_fragment() {
        assert!(
            release_url("https://github.com/joaofnds/trunk/releases/download/v1/a#token").is_err()
        );
    }

    #[test]
    fn a_host_given_as_a_number() {
        assert!(release_url("https://127.0.0.1/joaofnds/trunk/releases/download/v1/a").is_err());
    }

    #[test]
    fn a_user_name_without_a_password() {
        assert!(
            release_url("https://user@github.com/joaofnds/trunk/releases/download/v1/a").is_err()
        );
    }

    #[test]
    fn text_that_is_no_address() {
        assert!(release_url("latest.json").is_err());
    }
}
