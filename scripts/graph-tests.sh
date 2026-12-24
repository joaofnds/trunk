#!/usr/bin/env bash
#
# Run the commit-graph suites, which are trunk-git's unit tests, and nothing else.
#
#   scripts/graph-tests.sh [test filter or libtest flag…]
#
# With no argument it runs every test of the three pipeline modules but the fidelity check,
# whose repository rebuilds would slow each cycle of the mutation sweep. It builds trunk-git
# alone, in a target directory of its own: one package's build shares no features with the
# workspace's, so in the shared directory each would make the other compile again.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}"

if [ "$#" -eq 0 ]; then
	set -- graph:: placement:: graph_input:: --skip fidelity
fi

exec cargo test --quiet --no-fail-fast --manifest-path "$ROOT/src-tauri/Cargo.toml" \
	--package trunk-git --lib --target-dir "$TARGET/graph-build" -- "$@"
