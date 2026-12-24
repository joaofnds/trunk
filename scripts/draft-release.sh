#!/usr/bin/env bash
# Print the id of a tag's draft release, creating the draft when the tag has no release.
# Refuses a tag whose release is published, whose files users already download.
#
#   draft-release.sh <tag>
set -euo pipefail

export TAG=$1
releases="repos/${GITHUB_REPOSITORY:-}/releases"

existing=$(gh api --paginate "$releases" --jq '.[] | select(.tag_name == env.TAG) | "\(.id) \(.draft)"')

if [[ -z "$existing" ]]; then
    prerelease=false
    [[ "$TAG" == *-* ]] && prerelease=true
    gh api --method POST "$releases" --jq .id \
        -f tag_name="$TAG" -f name="$TAG" -F draft=true -F prerelease="$prerelease"
elif [[ "$existing" =~ ^([0-9]+)\ true$ ]]; then
    echo "${BASH_REMATCH[1]}"
else
    echo "::error::$TAG needs one draft release and nothing published, and has: $existing" >&2
    exit 1
fi
