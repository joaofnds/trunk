#!/usr/bin/env bash
#
# Accept a changed baseline of the design catalog, and of nothing else, recording why.
#
#   scripts/catalog-accept.sh "the reason the catalog changed"
#
# Refuses without a reason, and leaves every other baseline as it was.
set -euo pipefail

REASON="${1:-}"
if [ -z "$REASON" ]; then
	cat >&2 <<-'MSG'
		refusing to accept: no reason given.

		Look first at the two pictures `just visual` wrote in
		tests/visual/differences/. In catalog.difference.png, every differing pixel
		has to come from a change the user directed. In catalog.capture.png, enlarge
		the changed part and check that it is drawn right. Then say what changed:

		    just catalog-accept "the catalog gains the banner a failed push shows"

		A pixel the change does not explain is a defect. Never set
		TRUNK_ACCEPT_VISUAL_BASELINES by hand.
	MSG
	exit 1
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
. scripts/record-accepted.sh

accept_catalog() {
	TRUNK_ACCEPT_VISUAL_BASELINES=catalog just visual tests/visual/catalog.test.ts
}

record_accepted baselines docs/visual-baseline-changelog.md "$REASON" accept_catalog \
	tests/visual/baselines
