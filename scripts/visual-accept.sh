#!/usr/bin/env bash
#
# Accept changed visual baselines as intended, recording why.
#
#   scripts/visual-accept.sh "the reason these captures changed"
#
# Refuses without a reason. A visual baseline that moves is a suspected defect
# until someone has looked at the difference and written down why it is not.
set -euo pipefail

REASON="${1:-}"
if [ -z "$REASON" ]; then
	cat >&2 <<-'MSG'
		refusing to accept: no reason given.

		A differing capture is a break until someone has looked at it. Open the
		difference images `just visual` wrote to tests/visual/differences/ first.
		If the new rendering is intended, say why:

		    just visual-accept "rails now fade under clamped dots, per <decision>"

		Never set TRUNK_ACCEPT_VISUAL_BASELINES by hand, and accept only at the
		user's explicit direction. Where only the design catalog's baseline changed,
		use `just catalog-accept`.
	MSG
	exit 1
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
. scripts/record-accepted.sh

CHANGELOG="docs/visual-baseline-changelog.md"
if [ ! -f "$CHANGELOG" ]; then
	printf '# Visual baselines: accepted changes\n\nEach entry records a deliberate change to the committed captures, and why it was accepted.\nWritten by `scripts/visual-accept.sh` and `scripts/catalog-accept.sh`; see `docs/visual-regression.md`.\n' >"$CHANGELOG"
fi

accept_baselines() {
	TRUNK_ACCEPT_VISUAL_BASELINES=all just visual
}

record_accepted baselines "$CHANGELOG" "$REASON" accept_baselines tests/visual/baselines
