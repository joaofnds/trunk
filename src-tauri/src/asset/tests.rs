use super::*;
use crate::repo_path::RepoPath;

#[test]
fn an_asset_url_round_trips_spaces_and_slashes() {
    let asset = Asset {
        repo: "/Users/me/my repo".into(),
        rev: RevSpec::Head,
        path: "docs/a b/c.png".into(),
    };

    assert_eq!(Asset::parse(&asset.url()), Ok(asset));
}

#[test]
fn an_asset_url_round_trips_a_path_that_is_not_utf8() {
    let asset = Asset {
        repo: "/Users/me/my repo".into(),
        rev: RevSpec::Head,
        path: b"caf\xe9/a+b.png".as_slice().into(),
    };

    assert_eq!(Asset::parse(&asset.url()), Ok(asset));
}

#[test]
fn an_asset_url_names_its_repository_its_revision_and_its_path() {
    let asset = Asset {
        repo: "tailnet://delta/r".into(),
        rev: RevSpec::Commit {
            oid: "abc123de".repeat(5).parse().unwrap(),
        },
        path: "img/a b.png".into(),
    };

    assert_eq!(
        asset.url(),
        "trunk-asset://asset/?repo=tailnet%3A%2F%2Fdelta%2Fr&rev=commit-abc123deabc123deabc123deabc123deabc123de&path=img%2Fa%20b.png"
    );
}

#[test]
fn an_asset_is_read_from_every_url_the_frontend_writes() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../src/lib/asset-url-cases.json")).unwrap();

    let expected: Vec<(RepoPath, RevSpec, GitPath)> = cases
        .iter()
        .map(|case| {
            (
                case["repo"].as_str().unwrap().into(),
                serde_json::from_value(case["rev"].clone()).unwrap(),
                case["path"].as_str().unwrap().into(),
            )
        })
        .collect();

    let read: Vec<(RepoPath, RevSpec, GitPath)> = cases
        .iter()
        .map(|case| Asset::parse(case["url"].as_str().unwrap()).unwrap())
        .map(|asset| (asset.repo, asset.rev, asset.path))
        .collect();

    assert_eq!(read, expected);
}

#[test]
fn mime_for_ext_maps_common_images() {
    assert_eq!(mime_for_ext("a/b.png"), "image/png");
    assert_eq!(mime_for_ext("x.JPG"), "image/jpeg");
    assert_eq!(mime_for_ext("s.svg"), "image/svg+xml");
    assert_eq!(mime_for_ext("scan.TIFF"), "image/tiff");
    assert_eq!(mime_for_ext("photo.heic"), "image/heic");
    assert_eq!(mime_for_ext("weird.xyz"), "application/octet-stream");
}
