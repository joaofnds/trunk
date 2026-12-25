#!/usr/bin/env bash
# Print the release.json that nix/flake.nix reads, for a release or for the latest one.
#
#   nix-release.sh [tag]
set -euo pipefail

gh release view "$@" --repo joaofnds/trunk --json tagName,assets | jq '
  def file(name):
    (.assets[]
      | select(.name == name)
      | {url} + (.digest // "" | capture("^sha256:(?<sha256>[0-9a-f]{64})$")))
    // error("release \(.tagName) has no \(name) with a SHA-256");

  (.tagName | ltrimstr("v")) as $version
  | {
      version: $version,
      files: {
        "aarch64-darwin": file("Trunk_\($version)_aarch64.app.tar.gz"),
        "x86_64-linux": file("Trunk_\($version)_amd64.deb")
      }
    }
'
