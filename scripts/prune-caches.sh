#!/usr/bin/env bash
# Delete each cache of main that a newer one replaces. GitHub keeps 10 GB and evicts what
# was read longest ago, which is what a release restores (docs/release.md, Build cache).
set -euo pipefail

gh cache list --ref refs/heads/main --limit 1000 --json id,key,createdAt | jq -r '
  group_by(.key | sub("(-[0-9a-f]{8,})+$"; ""))[]
  | sort_by(.createdAt)[:-1][]
  | "\(.id) \(.key)"
' | while read -r id key; do
    echo "Deleting $key"
    gh cache delete "$id" < /dev/null
done
