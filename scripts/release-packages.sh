#!/usr/bin/env bash
# Hold a release to the packages its own builds made, by the hash each build recorded.
#
#   release-packages.sh hashes <folder>   print the hash and name of each package in a folder
#   release-packages.sh built             refuse such a list on stdin unless this run built it all
#   release-packages.sh check <tag>       refuse a tag's release unless this run built it all
set -euo pipefail

sha256() {
    if command -v sha256sum > /dev/null; then
        sha256sum
    else
        shasum -a 256
    fi | cut -d ' ' -f 1
}

hashes() {
    local folder=$1 package
    find "$folder" -type f \( -name '*.app.tar.gz' -o -name '*.dmg' -o -name '*.AppImage' \
        -o -name '*.deb' -o -name '*.rpm' -o -name '*.exe' -o -name '*.msi' \) |
        while read -r package; do
            echo "$(sha256 < "$package") $(basename "$package")"
        done
}

built() {
    local hash package
    recorded=$(mktemp -d)
    trap 'rm -rf "$recorded"' EXIT
    gh run download "$GITHUB_RUN_ID" --repo joaofnds/trunk --pattern 'package-hashes-*' --dir "$recorded"
    while read -r hash package; do
        if ! grep -rq "^$hash " "$recorded"; then
            echo "::error::$package on the release is not a package this run built." >&2
            exit 1
        fi
    done
}

check() {
    local tag=$1 packages
    packages=$(gh release view "$tag" --repo joaofnds/trunk --json assets |
        jq -r '.assets[] | select(.name != "latest.json") | "\(.digest // "unhashed" | ltrimstr("sha256:")) \(.name)"')
    if [[ -z $packages ]]; then
        echo "::error::$tag holds no package to publish." >&2
        exit 1
    fi

    built <<< "$packages"
}

case ${1:-} in
    hashes | built | check) "$@" ;;
    *)
        echo "usage: release-packages.sh hashes <folder> | built | check <tag>" >&2
        exit 2
        ;;
esac
