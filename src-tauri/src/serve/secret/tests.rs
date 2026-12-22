use super::*;

const WRITTEN: &str = "0123456789abcdef0123456789abcdef";

fn secret() -> Secret {
    Secret::parse(WRITTEN).unwrap()
}

macro_rules! admits {
        ($($name:ident: $target:expr => $admitted:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(secret().admits(&$target), $admitted);
                }
            )*
        };
    }

admits! {
    a_target_that_starts_with_the_secret_is_admitted: format!("/{WRITTEN}/hello") => true;
    the_secret_alone_is_admitted: format!("/{WRITTEN}") => true;
    the_secret_and_a_slash_is_admitted: format!("/{WRITTEN}/") => true;
    the_secret_and_a_query_is_admitted: format!("/{WRITTEN}?a=1") => true;
    the_root_without_the_secret_is_refused: "/" => false;
    a_path_without_the_secret_is_refused: "/hello" => false;
    an_empty_target_is_refused: "" => false;
    a_target_with_another_secret_of_the_same_length_is_refused:
        format!("/{}0/", &WRITTEN[..WRITTEN.len() - 1]) => false;
    a_target_with_the_secret_and_more_in_the_same_segment_is_refused:
        format!("/{WRITTEN}0/") => false;
    a_target_with_only_the_start_of_the_secret_is_refused:
        format!("/{}", &WRITTEN[..8]) => false;
}

#[test]
fn a_fresh_secret_is_256_bits_in_hex_and_differs_each_time() {
    let one = Secret::fresh().unwrap();
    let other = Secret::fresh().unwrap();

    assert_eq!(one.0.len(), 64);
    assert!(one.0.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(one, other);
}

#[cfg(unix)]
#[test]
fn a_written_secret_is_read_back_and_only_its_owner_may_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("data").join(NAME);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "an older file anyone could read").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

    secret().write(&path).unwrap();

    assert_eq!(Secret::read(&path), Some(secret()));
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn no_file_a_short_one_or_one_with_other_characters_is_no_secret() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(NAME);

    assert_eq!(Secret::read(&path), None);
    std::fs::write(&path, "short").unwrap();
    assert_eq!(Secret::read(&path), None);
    std::fs::write(&path, format!("{WRITTEN}/../x")).unwrap();
    assert_eq!(Secret::read(&path), None);
}

#[test]
fn a_secret_prints_as_no_more_than_that_it_is_one() {
    assert_eq!(format!("{:?}", secret()), "Secret(..)");
}

#[test]
fn the_serve_target_puts_the_secret_after_the_listener() {
    assert_eq!(
        secret().target("http://127.0.0.1:47811"),
        format!("http://127.0.0.1:47811/{WRITTEN}")
    );
}
