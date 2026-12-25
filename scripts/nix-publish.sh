#!/usr/bin/env bash
# Commit nix/, with its release.json, as the root of a flake tagged nix-<tag>, and move
# the nix branch to it when <tag> is the latest release.
#
#   nix-publish.sh <tag> <latest-tag>
set -euo pipefail

tag=$1
latest=$2

published=$(git ls-remote origin "refs/tags/nix-$tag")
if [ -n "$published" ]; then
    echo "nix-$tag is already published."
    exit 0
fi

refs=("refs/tags/nix-$tag")
previous=
if [ "$tag" = "$latest" ]; then
    refs+=(refs/heads/nix)
    previous=$(git ls-remote origin refs/heads/nix | cut -f1)
    if [ -n "$previous" ]; then
        git fetch --depth=1 origin "$previous"
    fi
fi

git add --force nix/release.json
flake=$(git write-tree --prefix=nix/)
commit=$(git commit-tree "$flake" ${previous:+-p "$previous"} -m "trunk ${tag#v}")
git push --atomic origin "${refs[@]/#/$commit:}"
