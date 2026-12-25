#!/usr/bin/env bash
#
# Capture every QA fixture repository as a committed golden-suite input.
#
#   scripts/graph-capture.sh
#
# Builds the three graph corpora from the trunk-fixtures crate into a throwaway
# directory and writes one `src-tauri/git/graph-corpus/inputs/<corpus>-<name>.json` per repository.
# The golden suite reads those files and builds no git repository, which keeps a mutation
# cycle cheap enough to sweep (`just graph-sweep`).
#
# Then rebuilds the named-rule shapes, the repositories the graph tests in
# `src-tauri/git/src/graph/tests/` would otherwise build inline, and writes
# `src-tauri/git/graph-corpus/rule-inputs/<shape>.json`. Those inputs are deliberately outside
# the golden corpus: they feed hand-asserted rule tests, not goldens, and the golden corpus
# tests demand a golden and an export for everything in `graph-corpus/inputs/`.
#
# Rerun this after editing a graph case in `src-tauri/fixtures/src/cases/` (`graph_lanes.rs`,
# `graph_merges.rs`, `stash_lanes.rs`), or any shape in
# `src-tauri/git/src/graph/tests/shapes/` or in `fidelity.rs` beside it.
# The Rust tests fail when a rule input no longer equals a fresh capture of its shape
# (`just graph-fidelity` runs that check alone). No golden notices an edited graph case: the
# goldens are computed from the committed inputs.
#
# This is NOT `graph-accept`. Capturing rewrites the inputs the goldens are computed
# from, which is upstream of the goldens themselves — so a capture that moves a layout
# turns the suite red, and that redness is the signal.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/src-tauri/git/graph-corpus/inputs"
MANIFEST="$ROOT/src-tauri/Cargo.toml"
TARGET="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}"

# The capture reads `worktree_dirty`, which decides stash lane assignment, and libgit2
# reads the operator's ~/.gitconfig through HOME whatever GIT_CONFIG_GLOBAL says.
# The crate isolates its own builds; the capture example does not, so it
# runs under a HOME with nothing in it. Only the example: mise and rustup locate their
# own configuration through HOME, so the cargo invocations keep the real one.
SCRUB=(env -u GIT_EDITOR -u EDITOR -u VISUAL)
ISOLATED=(env -u XDG_CONFIG_HOME)

CORPORA=(
	"stash-lanes:stash"
	"graph-lanes:lane"
	"graph-merges:merge"
)

EMPTY_HOME="$(mktemp -d)"
trap 'rm -rf "$EMPTY_HOME"' EXIT
CORPUS="$(mktemp -d)"
trap 'rm -rf "$CORPUS" "$EMPTY_HOME"' EXIT

"${SCRUB[@]}" cargo run --quiet --manifest-path "$MANIFEST" -p trunk-fixtures -- \
	build 04-graph-lanes 05-graph-merges 06-stash-lanes --out "$CORPUS" >/dev/null

"${SCRUB[@]}" cargo build --quiet --package trunk-git --manifest-path "$MANIFEST" \
	--target-dir "$TARGET/graph-build" --features test-util --example graph_capture

mkdir -p "$OUT"
written=0

for entry in "${CORPORA[@]}"; do
	subdir="${entry%%:*}"
	prefix="${entry##*:}"
	for repo in "$CORPUS/$subdir"/*; do
		# The corpus directories hold non-repository files too; the bare fixture has no
		# `.git`, its HEAD sits at the top level.
		[ -d "$repo/.git" ] || [ -f "$repo/HEAD" ] || continue

		name="$(basename "$repo")"
		"${ISOLATED[@]}" HOME="$EMPTY_HOME" "$TARGET/graph-build/debug/examples/graph_capture" "$repo" >"$OUT/$prefix-$name.json"
		written=$((written + 1))
	done
done

# The three corpora hold 48 repositories. Fewer means a corpus directory was renamed
# in the crate and the glob above walked past it, leaving stale inputs committed.
if [ "$written" -ne 48 ]; then
	echo "captured $written fixture inputs, expected 48: a corpus directory under the crate no longer matches CORPORA" >&2
	exit 1
fi

printf 'captured %d fixture inputs into %s\n' "$written" "${OUT#"$ROOT"/}"

# The named-rule shapes are test code, not a fixture case, so a test writes them.
TRUNK_CAPTURE_GRAPH_INPUTS=1 "$ROOT/scripts/graph-tests.sh" fidelity >/dev/null

printf 'captured the named-rule inputs into %s\n' "src-tauri/git/graph-corpus/rule-inputs"
