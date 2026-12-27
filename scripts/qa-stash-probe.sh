#!/usr/bin/env bash
#
# Dump the graph layout of every QA stash fixture, one text file per repo.
#
#   scripts/qa-stash-probe.sh OUTPUT_DIR [FIXTURE_DIR]
#
# The fixtures are built from fixed timestamps, so two runs over an unchanged
# tree are byte-identical: capture a baseline before a change, capture again
# after, and `diff -r` the two directories to see exactly which fixtures moved.
#
# The probe runs under an empty HOME, because libgit2 reads ~/.gitconfig through it whatever
# GIT_CONFIG_GLOBAL says, and the layout depends on core.excludesFile, core.fileMode and
# core.autocrlf. The cargo build keeps the real HOME, where mise and rustup look.
set -euo pipefail

OUT="${1:?usage: scripts/qa-stash-probe.sh OUTPUT_DIR [FIXTURE_DIR]}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FIXTURES="${2:-$ROOT/repos/stash-lanes}"
OUT="${OUT%/}"
FIXTURES="${FIXTURES%/}"

MANIFEST="$ROOT/src-tauri/Cargo.toml"
TARGET="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}"

if [ ! -d "$FIXTURES" ]; then
	echo "no fixtures at $FIXTURES. Build them with 'just fixtures 06-stash-lanes', or pass their directory as the second argument" >&2
	exit 1
fi

cargo build --quiet --workspace --manifest-path "$MANIFEST" --example graph_probe
EMPTY_HOME="$(mktemp -d)"
trap 'rm -rf "$EMPTY_HOME"' EXIT

mkdir -p "$OUT"
for repo in "$FIXTURES"/*/; do
	repo="${repo%/}"
	name="$(basename "$repo")"
	if [ ! -d "$repo/.git" ] && [ ! -f "$repo/HEAD" ]; then
		continue
	fi
	env -u XDG_CONFIG_HOME HOME="$EMPTY_HOME" "$TARGET/debug/examples/graph_probe" "$repo" >"$OUT/$name.txt"
	printf '  %s\n' "$name"
done

printf '\nLayouts in %s\n' "$OUT"
