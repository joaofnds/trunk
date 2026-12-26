#!/usr/bin/env bash
# Give a tag's draft release the feed its in-app updates come from. No step does anything
# while no target updates in the app, or for a pre-release, whose feed no copy reads.
#
#   updater-feed.sh hashes <bundle folder>     print the hash of each package a build made
#   updater-feed.sh download <tag> <folder>    fetch the packages, refusing any no build made
#   updater-feed.sh sign <tag> <folder>        sign them with the private key in UPDATER_KEY
#   updater-feed.sh publish <tag> <folder>     add the feed that lists them to the release
#
# Only sign is given the key, and it runs nothing but the signer.
set -euo pipefail
shopt -s nullglob

cd "$(dirname "$0")/.."

tool() {
    cargo run --quiet --locked --manifest-path src-tauri/Cargo.toml -p trunk-update-release -- "$@"
}

packages() {
    local tag=$1
    if [[ $tag != *-* ]]; then
        tool packages src-tauri/updater-targets.json "${tag#v}"
    fi
}

hash_of() {
    if command -v sha256sum > /dev/null; then
        sha256sum < "$1"
    else
        shasum -a 256 < "$1"
    fi | cut -d ' ' -f 1
}

hashes() {
    local bundles=$1 package
    find "$bundles" -type f \
        \( -name '*.app.tar.gz' -o -name '*.AppImage' -o -name '*.exe' -o -name '*.msi' \) |
        while read -r package; do hash_of "$package"; done
}

download() {
    local tag=$1 folder=$2 wanted package built
    wanted=$(packages "$tag")
    if [[ -z $wanted ]]; then
        return
    fi

    built=$(mktemp -d)
    gh run download "$GITHUB_RUN_ID" --repo joaofnds/trunk --pattern 'package-hashes-*' --dir "$built"
    for package in $wanted; do
        gh release download "$tag" --repo joaofnds/trunk --pattern "$package" --dir "$folder"
        if ! grep -rqx "$(hash_of "$folder/$package")" "$built"; then
            echo "::error::$package on $tag is not a package this run built." >&2
            exit 1
        fi
    done
    rm -rf "$built"
}

sign() {
    local tag=$1 folder=$2 package
    for package in "$folder"/*; do
        if [[ -z ${UPDATER_KEY:-} ]]; then
            echo "::error::UPDATER_KEY is not set, so the in-app updates of $tag cannot be signed." >&2
            exit 1
        fi

        TAURI_SIGNING_PRIVATE_KEY=$UPDATER_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD='' \
            bun tauri signer sign --app-version "${tag#v}" "$package"
    done
}

publish() {
    local tag=$1 folder=$2 wanted
    wanted=$(packages "$tag")
    if [[ -z $wanted ]]; then
        echo "No target updates in the app from $tag, so it gets no feed."
        return
    fi

    tool feed src-tauri/updater-targets.json src-tauri/tauri.conf.json "${tag#v}" "$folder" > "$folder/latest.json"
    if [[ $(gh release view "$tag" --repo joaofnds/trunk --json isDraft --jq .isDraft) != true ]]; then
        echo "::error::$tag is published, so installed copies already read its feed." >&2
        exit 1
    fi

    gh release upload "$tag" "$folder/latest.json" --repo joaofnds/trunk --clobber
}

case ${1:-} in
    hashes | download | sign | publish) "$@" ;;
    *)
        echo "usage: updater-feed.sh hashes <bundle folder> | (download | sign | publish) <tag> <folder>" >&2
        exit 2
        ;;
esac
