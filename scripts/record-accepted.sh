# Sourced by graph-accept.sh, visual-accept.sh and catalog-accept.sh.

# record_accepted <noun> <changelog> <reason> <rewrite> <directory>...
#
# Runs the function <rewrite> and records in <changelog> which files of the
# directories it changed. A run that fails part way has still rewritten the ones
# it reached, and the next run would find them unchanged, so they are recorded
# before the failure is reported.
record_accepted() {
	local noun="$1" changelog="$2" reason="$3" rewrite="$4"
	shift 4

	local before changed status=0
	before="$(fingerprints "$@")"
	"$rewrite" || status=$?
	changed="$(comm -3 <(printf '%s\n' "$before") <(fingerprints "$@") |
		sed -nE 's/^[[:space:]]*[0-9a-f]+  //p' | sort -u)"

	if [ -z "$changed" ]; then
		echo "no $noun changed; nothing recorded." >&2
		return "$status"
	fi

	{
		printf '\n## %s\n\n%s\n' "$(date -u '+%Y-%m-%d')" "$reason"
		if [ "$status" -ne 0 ]; then
			printf '\nThe accepting run failed part way, so these are only the %s it reached.\n' "$noun"
		fi
		printf '\nChanged %s:\n\n' "$noun"
		printf '%s\n' "$changed" | sed 's/^/    /'
	} >>"$changelog"

	printf '\nRecorded in %s. Review the diff of %s before committing.\n' "$changelog" "$*" >&2
	return "$status"
}

# Content, not `git status`: a file new since the last commit is listed there on
# every run, whether or not this one changed it.
fingerprints() {
	local directory
	for directory in "$@"; do
		[ ! -d "$directory" ] || find "$directory" -type f -exec shasum {} +
	done | sort
}
