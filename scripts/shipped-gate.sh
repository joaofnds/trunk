#!/usr/bin/env bash
# Fail when a release binary holds what the `test-util` feature compiles in, a trust root
# the environment names among it (docs/decisions/2026-08-31-test-only-api-on-production-types.md).
set -euo pipefail

binary=$1
affordance=TRUNK_TAILNET_ROOT

if ! grep -rqF "\"$affordance\"" "$(dirname "$0")/../src-tauri/src"; then
    echo "shipped-gate: no source names $affordance any more, so its absence proves nothing" >&2
    exit 1
fi

if grep -qaF "$affordance" "$binary"; then
    echo "shipped-gate: $binary was built with test-util, since it reads $affordance" >&2
    exit 1
fi
