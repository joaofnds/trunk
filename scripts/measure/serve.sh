# Sourced by the measure recipe.

serve_app() {
	local app_host="$1"

	# The bridge seeds a repository before it writes the token, so vite can be
	# ready first. The page imports the token with ?raw at module load and vite
	# caches that, so a browser opening early binds a missing or stale token and
	# every request 403s until the module cache is cleared. Wait for the token
	# this run wrote before saying the page is ready.
	rm -f scripts/measure/.bridge-token.txt
	TRUNK_APP_HOST="$app_host" bun scripts/measure/bridge.ts &
	bunx vite --port 1420 --strictPort &
	for _ in $(seq 1 60); do
		[ -s scripts/measure/.bridge-token.txt ] && break
		sleep 1
	done
	[ -s scripts/measure/.bridge-token.txt ] || {
		echo "bridge did not write a token" >&2
		return 1
	}
}

stop_serving() {
	kill $(jobs -p) 2> /dev/null || true
}
