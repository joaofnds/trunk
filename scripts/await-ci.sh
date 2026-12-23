#!/usr/bin/env bash
# Wait for the CI run of a commit pushed to main, and fail unless it succeeded.
# The caller bounds the wait: a commit no push to main ended on never gets a run.
set -euo pipefail

commit=$1
pause=$2

while true; do
    run=$(gh run list --workflow ci.yml --commit "$commit" --event push --limit 1 \
        --json status,conclusion --jq '.[] | "\(.status) \(.conclusion)"')
    case "$run" in
        "completed success")
            echo "CI succeeded"
            exit 0
            ;;
        completed*)
            echo "::error::CI on $commit ended as '${run#completed }'. Re-run it, then re-run this job." >&2
            exit 1
            ;;
        "") echo "CI has no run yet" ;;
        *) echo "CI is ${run%% *}" ;;
    esac
    sleep "$pause"
done
