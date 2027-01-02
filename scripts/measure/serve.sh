# Sourced by the measure and bombadil recipes.

serve_app() {
	local app_host="$1"

	# Starting beside a running bridge removes the token that one serves with.
	if curl --silent --output /dev/null --max-time 2 http://127.0.0.1:8732; then
		echo "the measurement page is already being served, and a second run cannot share its ports" >&2
		return 1
	fi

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

# Vite writes Node's compile cache into TMPDIR as it exits, so whoever removes that
# folder next has to find both servers gone.
stop_serving() {
	kill $(jobs -p) 2> /dev/null || true
	wait
}
