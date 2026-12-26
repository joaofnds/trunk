#!/usr/bin/env bash
# Give a tag's draft release the feed its in-app updates come from. No step does anything
# while no target updates in the app, or for a pre-release, whose feed no copy reads.
#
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

download() {
    local tag=$1 folder=$2 wanted package
    wanted=$(packages "$tag")
    if [[ -z $wanted ]]; then
        return
    fi

    for package in $wanted; do
        gh release download "$tag" --repo joaofnds/trunk --pattern "$package" --dir "$folder"
    done
    scripts/release-packages.sh hashes "$folder" | scripts/release-packages.sh built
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
    download | sign | publish) "$@" ;;
    *)
        echo "usage: updater-feed.sh (download | sign | publish) <tag> <folder>" >&2
        exit 2
        ;;
esac
