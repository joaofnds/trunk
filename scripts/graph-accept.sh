#!/usr/bin/env bash
#
# Accept a new commit-graph layout as intended, recording why.
#
#   scripts/graph-accept.sh "the reason this layout changed"
#
# Refuses without a reason. A graph golden that moves is a suspected defect until
# someone writes down why it is not; regenerating without that note destroys the
# only signal the goldens exist to produce.
set -euo pipefail

REASON="${1:-}"
if [ -z "$REASON" ]; then
	cat >&2 <<-'MSG'
		refusing to regenerate: no reason given.

		A red graph golden is a suspected defect, not a stale artifact. Investigate
		first. If the new layout is genuinely intended, say why:

		    just graph-accept "second parent now sorts above the first, per <decision>"

		Never set TRUNK_ACCEPT_GRAPH_GOLDENS by hand, and accept only at the
		user's explicit direction.
	MSG
	exit 1
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
. scripts/record-accepted.sh

CHANGELOG="docs/commit-graph-changelog.md"
if [ ! -f "$CHANGELOG" ]; then
	printf '# Commit graph: accepted layout changes\n\nEach entry records a deliberate change to the pinned layout, and why it was accepted.\nWritten by `scripts/graph-accept.sh`; see `.claude/rules/commit-graph.md`.\n' >"$CHANGELOG"
fi

# The layout the backend computes, then the render the frontend paints from it,
# which reads the exports the first run rewrites. Both halves of the guarantee
# move together, so both are accepted under one reason.
accept_goldens() {
	export TRUNK_ACCEPT_GRAPH_GOLDENS=1
	scripts/graph-tests.sh matches_its_committed &&
		bun run test -- --run src/components/graph/CommitGraph.render.test.ts
}

record_accepted goldens "$CHANGELOG" "$REASON" accept_goldens \
	src-tauri/git/graph-corpus/goldens src/__tests__/goldens/graph-render
