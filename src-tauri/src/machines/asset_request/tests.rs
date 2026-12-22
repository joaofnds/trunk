use super::*;

#[test]
fn an_asset_on_another_machine_is_asked_for_by_its_path_on_that_machine() {
    let asset = AssetRequest::of(
        "trunk-asset://asset/?repo=tailnet%3A%2F%2Fdelta%2FUsers%2Fada%2Fmy%20repo&rev=index&path=img%2Fa%20b.png&v=7",
    );

    assert_eq!(
        asset,
        Some(AssetRequest {
            machine: "delta".into(),
            repo: "/Users/ada/my repo".into(),
            url: "trunk-asset://asset/?repo=%2FUsers%2Fada%2Fmy%20repo&rev=index&path=img%2Fa%20b.png"
                .into(),
            mime: "image/png",
        })
    );
}

#[test]
fn an_asset_is_served_as_its_name_says_whatever_it_is() {
    let asset = AssetRequest::of(
        "trunk-asset://asset/?repo=tailnet%3A%2F%2Fdelta%2Fr&rev=head&path=page.html",
    );

    assert_eq!(
        asset.map(|asset| asset.mime),
        Some("application/octet-stream")
    );
}

#[test]
fn an_asset_on_this_machine_is_asked_of_no_machine() {
    assert_eq!(
        AssetRequest::of("trunk-asset://asset/?repo=%2Fr&rev=head&path=a.png"),
        None
    );
}
