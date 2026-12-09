set shell := ["bash", "-euo", "pipefail", "-c"]

# Sessions inherit whatever RUSTUP_TOOLCHAIN their startup environment computed
# (mise, shell profile, none), which has run the gate on three different
# compilers against one shared target dir — every switch rebuilds the world.
# Drop it so every recipe resolves through rust-toolchain.toml.
unexport RUSTUP_TOOLCHAIN

manifest := "src-tauri/Cargo.toml"
# Cargo resolves features across the packages one command selects, and the terminal app
# turns on rustix and mio features the application leaves off. A recipe that builds
# what the gate builds selects the whole workspace and picks its targets by name, so it
# reuses the gate's build instead of compiling a second copy beside it.
workspace := "--workspace --manifest-path " + manifest
# Cargo's output root, honouring CARGO_TARGET_DIR the way cargo itself does.
target := env("CARGO_TARGET_DIR", justfile_directory() / "src-tauri/target")

# The Rust suite drives real `git` subprocesses. Without this the developer's
# editor vars and global git config decide which path a test takes, and the
# rebase editor-pin guards pass with the production fix reverted. A system
# config that sets commit.gpgsign or core.hooksPath would do the same to the
# commit tests.
scrubbed_env := "env -u GIT_EDITOR -u EDITOR -u VISUAL GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1"

# libgit2 ignores both GIT_CONFIG variables above and finds the global configuration
# through HOME and XDG_CONFIG_HOME, so an excludes file or a core.editor there changes
# what the in-process reads see. The test processes run with no XDG_CONFIG_HOME and
# with HOME at a path that does not exist, as Debian's nobody account has it, where
# libgit2 finds no configuration and a test writing into its home fails rather than
# writes into the developer's. Cargo keeps both, for its own configuration.
tests_without_home := "--config \"target.'cfg(all())'.runner = ['env', '-u', 'XDG_CONFIG_HOME', 'HOME=/nonexistent']\""

# The tests that start a watch and wait on its file events: the Rust ones as a
# nextest filter, and the application harness files whose other machine runs a real
# watch, since the harness fakes the app's own. `just check` leaves them to
# `just file-events` and CI. On macOS the build and the rest of the suite write
# enough files that fseventsd falls behind, and a watch started during that backlog,
# or up to two minutes after it, can receive nothing for longer than a test waits. A
# stream already running keeps getting events, so it is the watches a test starts
# that go silent. A test that starts a watch belongs in one of these.
file_event_tests := "binary(test_integ_watcher) | binary(test_integ_host) | binary(test_serve) | binary(test_background_fetch) | (package(trunk-tui) & test(/^watch::/))"
file_event_app_tests := "tests/app/remote-changes.test.ts"

# List available recipes
default:
    @just --list

# ── Dev ──────────────────────────────────────────────

# Start development server (own identifier so dev state never clobbers the installed app's)
dev: target-sweep
    bun run tauri dev -c tauri.dev.conf.json

# Run the terminal app on a repository, the current directory when none is named (`just tui ~/code/repo`)
[no-cd]
[positional-arguments]
tui *repository: target-sweep
    cargo run --manifest-path {{justfile_directory() / manifest}} -p trunk-tui -- "$@"

# Build and launch the Trunk Dev .app bundle under the dev identifier (docs/build-environment.md)
dev-app: target-sweep
    #!/usr/bin/env bash
    set -euo pipefail
    # mise's python ships an `xattr` that shadows the system one and rejects the
    # `-r` that tauri's bundling step passes it.
    PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH" bun run tauri build --debug -b app -c tauri.dev.conf.json
    open -n "{{target}}/debug/bundle/macos/Trunk Dev.app"

# Build the drive instance an agent starts and drives through commands, no screen tools (scripts/drive/drive.ts).
# It compiles into a target dir of its own, so the shared debug `trunk` stays the plain dev build
# that the review CLI and `just dev` expect, and switching features rebuilds nothing there.
drive-build: target-sweep
    VITE_TRUNK_DRIVE=1 bunx vite build --outDir dist-drive --emptyOutDir
    TAURI_CONFIG="$(cat tauri.drive.conf.json)" cargo build --manifest-path {{manifest}} --target-dir "{{target}}/drive-build" --bin trunk --features drive,tauri/custom-protocol
    rm -f "{{target}}/debug/trunk-drive"
    cp "{{target}}/drive-build/debug/trunk" "{{target}}/debug/trunk-drive"

# Start two drive instances on copies of a fixture repository, read their commit rows back through
# the socket, commit through one's form and check the other's files are untouched, check the page
# keeps drawing while covered and its snapshot shows the interface, and check from an activation
# log that neither became the active application
drive-smoke: drive-build
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- build graph-lanes
    mkdir -p "{{target}}/drive"
    swiftc -O scripts/drive/activations.swift -o "{{target}}/drive/activations"
    bun scripts/drive/smoke.ts "{{target}}/debug/trunk-drive" repos/graph-lanes/02-local-ahead-no-remote "{{target}}/drive/activations"

# Drive one instance through the native paths (Edit > Find, Delete answered by its dialog, Cmd+Z and Cmd+Shift+Z, Open Repository) and check it never became the active application
drive-native: drive-build
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- build graph-lanes
    mkdir -p "{{target}}/drive"
    swiftc -O scripts/drive/activations.swift -o "{{target}}/drive/activations"
    bun scripts/drive/native.ts "{{target}}/debug/trunk-drive" repos/graph-lanes/02-local-ahead-no-remote "{{target}}/drive/activations"

# Dev server with performance instrumentation on (samples: /tmp/trunk-perf/samples.jsonl)
perf:
    VITE_PERF=1 bun run tauri dev -c tauri.dev.conf.json

# Per-operation timing distributions from the last `just perf` session (`just perf-report 100` also lists each sample at or over 100ms)
perf-report over="":
    bun run scripts/perf-report.ts {{ if over == "" { "" } else { "--over " + over } }}

# The review UI over mock data, no app around it: http://localhost:1430/src/prototype/review/
prototype:
    bunx vite --port 1430 --strictPort

# Production build
build: target-sweep
    bun run tauri build

# Remove build output no build has read for two days, since Cargo keeps every superseded build and each release bump supersedes the whole workspace (milliseconds)
target-sweep:
    python3 scripts/target_sweep.py "{{target}}"

# Preview Cargo's workspace debug cleanup; --apply removes it and rebuilds our crates next time
[positional-arguments]
prune-cache *args:
    #!/usr/bin/env bash
    set -euo pipefail
    case "$#:${1-}" in
        0:) set -- --dry-run ;;
        1:--apply) set -- ;;
        *) printf '%s\n' 'Usage: just prune-cache [--apply]' >&2; exit 2 ;;
    esac
    printf '%s\n' 'Workspace debug output only. Dependencies stay; our crates rebuild after --apply.'
    exec cargo clean --manifest-path "{{manifest}}" --workspace --profile dev "$@"

# Rebuild every platform icon from one 1024px master; the icns stays under 1 MiB (scripts/icons.sh)
icons master="src-tauri/icons/icon.png":
    scripts/icons.sh {{ master }}

# ── Release ──────────────────────────────────────────

# Cut the next major, minor or patch release, computing the version from the newest tag (scripts/release-next.ts)
release-bump level:
    #!/usr/bin/env bash
    set -euo pipefail
    # The level reaches `just release` only as a version this script has already
    # validated into an x.y.z triplet, so an unrecognized or metacharacter-bearing
    # argument dies here rather than reaching a git command.
    version="$(bun run scripts/release-next.ts {{ quote(level) }})"
    just release "$version"

# Bump the four version manifests to <version> in one commit and tag it (scripts/release-apply.ts)
release version:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "$(git status --porcelain)" ]; then
        echo "::error::working tree is dirty; commit or stash before releasing, so a tag is always cut from exactly what it claims to ship." >&2
        exit 1
    fi
    # A prior run that committed but failed before tagging (or was interrupted
    # between the two) leaves HEAD on a bump commit with no matching tag. A
    # retry must not re-commit on top of it — recognize the state and refuse.
    head_subject="$(git log -1 --format=%s)"
    if [[ "$head_subject" == "chore(release): bump version to "* ]]; then
        stuck_version="${head_subject#chore(release): bump version to }"
        if [ -z "$(git tag --points-at HEAD --list "v${stuck_version}")" ]; then
            echo "::error::HEAD is already a bump commit for ${stuck_version} with no v${stuck_version} tag on it — a prior run committed but never tagged. Tag it by hand (git tag v${stuck_version}) or reset past it before retrying." >&2
            exit 1
        fi
    fi
    # scripts/release.ts's requireIncrement also rejects a non-x.y.z shape,
    # but that check only runs after this line, so quote() here is what keeps
    # a shell metacharacter in {{ version }} from being interpreted below —
    # defense in depth, following the quote() precedent at graph-accept/graph-svg.
    bun run scripts/release-apply.ts {{ quote(version) }}
    git add package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
    git commit -m {{ quote("chore(release): bump version to " + version) }}
    git tag {{ quote("v" + version) }}

# ── Checks ───────────────────────────────────────────

# Static checks only — no compile, no tests (~3s)
quick: fmt biome svelte-check

# Everything that touches the frontend (~14s)
front: biome svelte-check vitest

# Everything that touches Rust (~12s, more after an edit)
rust: fmt clippy clippy-shipped cargo-test

# Run all checks (run before committing)
check: fmt biome svelte-check clippy clippy-shipped cargo-test vitest graph-sweep-check app-test toolchain-parity mise-parity dev-conf-parity contrast visual machine-hygiene

# No tool in the repo leaves state on the machine that outlives it, such as a virtual display WindowServer keeps until it restarts, and the build cache sweep keeps only what a build still reads (milliseconds)
machine-hygiene:
    cd scripts && python3 -m unittest test_machine_hygiene test_target_sweep

# Every audited text/background pair in src/tokens.css still clears its WCAG target (milliseconds)
contrast:
    bun scripts/contrast/re-audit-verify.mjs

# Verify every file naming the rust version, or the macOS deployment target, names the same one, and the cask names the macOS release of that target (milliseconds)
toolchain-parity:
    #!/usr/bin/env bash
    set -euo pipefail
    pinned=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)
    mised=$(sed -n 's/^rust *= *"\(.*\)"/\1/p' mise.toml)
    released=$(sed -n 's/^ *toolchain: *\(.*\)/\1/p' .github/workflows/release.yml)
    for pair in "mise.toml:$mised" "release.yml:$released"; do
        if [ "${pair#*:}" != "$pinned" ]; then
            echo "::error::${pair%%:*} says '${pair#*:}', rust-toolchain.toml says '$pinned' — a rustup directory override outranks both, so the mismatch would build on the pin with the other file's targets and caches. Make them equal."
            exit 1
        fi
    done
    noded=$(sed -n 's/^node *= *"\(.*\)"/\1/p' mise.toml)
    running=$(node --version)
    if [ -z "$noded" ] || [ "$running" != "v$noded" ]; then
        echo "::error::mise.toml pins node '$noded' and this run's node is '$running'. The vitest forks run on whatever node is first on PATH, so an unpinned or shadowed node runs the suite on a different V8 here and in CI. Pin it in mise.toml and run the recipe through mise."
        exit 1
    fi
    bundled=$(sed -n 's/^ *"minimumSystemVersion": *"\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json)
    exported=$(sed -n 's/^MACOSX_DEPLOYMENT_TARGET *= *"\(.*\)"/\1/p' .cargo/config.toml 2>/dev/null || true)
    if [ -z "$bundled" ] || [ "$exported" != "$bundled" ]; then
        echo "::error::.cargo/config.toml sets MACOSX_DEPLOYMENT_TARGET to '$exported' and tauri.conf.json's bundle.macOS.minimumSystemVersion is '$bundled'. tauri build exports the second to cargo and every other build takes the first, so a mismatch recompiles the C dependencies and everything built on them on every switch between \`just dev-app\` and any other build (docs/build-environment.md). Make them equal."
        exit 1
    fi
    casked=$(sed -n 's/^ *depends_on macos: :\([a-z_]*\)$/\1/p' scripts/homebrew-cask.sh)
    case "${bundled%%.*}" in
        13) release=ventura ;;
        14) release=sonoma ;;
        15) release=sequoia ;;
        26) release=tahoe ;;
        27) release=golden_gate ;;
        *) release="" ;;
    esac
    if [ -z "$release" ] || [ "$casked" != "$release" ]; then
        echo "::error::scripts/homebrew-cask.sh says 'depends_on macos: :$casked' and tauri.conf.json's bundle.macOS.minimumSystemVersion is '$bundled', which belongs to '${release:-a release this recipe does not name}'. Homebrew names a floor only by release, so the cask names the release of the bundle's floor, or brew installs an app that macOS then refuses to open. Make them agree, adding the release to this recipe when it is new."
        exit 1
    fi

# Verify every mise-action step pins the same mise version and skips the agents-only guides CLI (milliseconds)
mise-parity:
    #!/usr/bin/env bash
    set -euo pipefail
    uses=$(grep -c 'uses: jdx/mise-action' .github/workflows/*.yml | cut -d: -f2 | paste -sd+ - | bc)
    pinned=$(grep -A 2 'uses: jdx/mise-action' .github/workflows/*.yml | grep -c 'version: ' || true)
    if [ "$uses" != "$pinned" ]; then
        echo "::error::$uses mise-action steps but $pinned carry a 'version:' on the two lines after 'uses:'. Without it the action installs whatever mise tagged most recently. A tag is readable before its release binaries finish uploading, and every runner 404s during that window. Pin the same version as the others."
        exit 1
    fi
    versions=$(grep -A 2 'uses: jdx/mise-action' .github/workflows/*.yml | sed -n 's/.*version: *//p' | sort -u)
    if [ "$(echo "$versions" | wc -l)" -ne 1 ]; then
        echo "::error::mise-action steps disagree on the version: $(echo "$versions" | paste -sd' ' -). CI and release must install the same mise. Make them equal."
        exit 1
    fi
    for f in $(grep -l 'uses: jdx/mise-action' .github/workflows/*.yml); do
        if ! grep -qE 'install_args:|MISE_DISABLE_TOOLS: npm:modern-web-guidance' "$f"; then
            echo "::error::$f runs mise-action with neither 'install_args:' nor a top-level 'MISE_DISABLE_TOOLS: npm:modern-web-guidance', so every job in it installs the guides CLI that only agents use. Add the env line the other workflows carry."
            exit 1
        fi
    done

# Verify the dev and drive overlays' windows equal the shipped one plus their own keys (milliseconds)
dev-conf-parity:
    #!/usr/bin/env bash
    set -euo pipefail
    python3 - <<'EOF'
    import json, sys
    shipped_config = json.load(open("src-tauri/tauri.conf.json"))
    dev_config = json.load(open("tauri.dev.conf.json"))
    if shipped_config["productName"] != "Trunk" or dev_config.get("productName") != "Trunk Dev":
        print("::error::the shipped product must be named 'Trunk' and the dev overlay must rename it to 'Trunk Dev', so both running apps are distinguishable in macOS.")
        sys.exit(1)
    shipped = shipped_config["app"]["windows"]
    dev = dev_config["app"]["windows"]
    dev_only = {"acceptFirstMouse": True}
    stripped = [{k: v for k, v in w.items() if k not in dev_only} for w in dev]
    missing = [k for w in dev for k, v in dev_only.items() if w.get(k) != v]
    if stripped != shipped or missing:
        print("::error::tauri.dev.conf.json's windows must equal tauri.conf.json's plus acceptFirstMouse=true. The overlay replaces the array whole (RFC 7396), so a shipped window change not copied there is silently absent from `just dev-app`, and without acceptFirstMouse a session's background clicks never reach the webview.")
        sys.exit(1)
    drive = json.load(open("tauri.drive.conf.json"))["app"]["windows"]
    drive_only = {"visible": False, "focus": False, "incognito": True}
    stripped = [{k: v for k, v in w.items() if k not in drive_only} for w in drive]
    missing = [k for w in drive for k, v in drive_only.items() if w.get(k) != v]
    if stripped != shipped or missing:
        print("::error::tauri.drive.conf.json's windows must equal tauri.conf.json's plus visible=false, focus=false and incognito=true. The overlay replaces the array whole (RFC 7396), so a shipped window change not copied there is silently absent from `just drive-build`, and a drive window that is visible or focused at creation covers the user's screen before the drive route can send it to the back, and one that is not incognito keeps a WebKit store under ~/Library that every drive instance shares.")
        sys.exit(1)
    EOF

# Check Rust formatting
fmt:
    cargo fmt --all --manifest-path {{manifest}} --check

# Lint & format with Biome
biome:
    bunx biome ci .

# Separate passes, because `biome check --write` (2.5.14) rewrites expressions
# inside Svelte markup into code Svelte cannot parse, while the format and lint
# passes alone preserve valid Svelte markup. The import-sorting assist runs only
# through `check`, so it gets the script files alone. A Svelte file's imports are
# sorted by hand. It runs first, because merging two imports can leave a line
# only the format pass wraps. The perl filter drops tracked files deleted from
# the worktree, which Biome would report as an internal error.
# Apply Biome's formatting, safe lint fixes and import order in place
fix:
    git ls-files --cached --others --exclude-standard -z '*.ts' '*.js' '*.mjs' | perl -0ne 'chomp; print "$_\0" if -e' | xargs -0 bunx biome check --write --formatter-enabled=false --linter-enabled=false
    bunx biome format --write .
    bunx biome lint --write .

# Svelte type checking
svelte-check:
    bun run check

# Clippy lints, with the drive route on so its feature-gated module is linted too.
# The route reaches into AppKit, so it builds on macOS only and Linux lints without it.
clippy: target-sweep
    cargo clippy --workspace --manifest-path {{manifest}} --all-targets {{ if os() == "macos" { "--features trunk/drive" } else { "" } }} -- -D warnings

# Clippy the configuration that actually ships. `clippy` above passes
# --all-targets, which pulls in the dev targets, and the app's dev-dependencies
# on trunk-git and trunk-review turn `test-util` on for all of them, so the
# feature-off build is the one configuration nothing else compiles. Without this recipe, code that
# reads a `test-util`-gated field from ungated code passes `just check` and
# fails only at `tauri build`.
clippy-shipped: target-sweep
    cargo clippy --workspace --manifest-path {{manifest}} --lib --bins -- -D warnings

# Run Rust tests (nextest, pinned in mise.toml). nextest runs every test
# binary in parallel where `cargo test` runs them serially — measured 7.2s
# against 17s on the same suites (TRUNK-67).
#
# No `--doc` line: there are no runnable doctests, and the rustdoc pass alone
# takes about 8s. `test_doctest_guard.rs` fails if that stops being true.
#
# The tests that wait on file events are `cargo-test-file-events`, apart.
cargo-test: target-sweep
    {{scrubbed_env}} cargo nextest run {{tests_without_home}} --workspace --manifest-path {{manifest}} -E 'not ({{file_event_tests}})'

# The Rust tests that wait on file events (`file_event_tests`), which CI's macOS job runs before the rest
cargo-test-file-events: target-sweep
    {{scrubbed_env}} cargo nextest run {{tests_without_home}} --workspace --manifest-path {{manifest}} -E '{{file_event_tests}}'

# Every test that waits on file events, which `just check` leaves out. Run it with the machine otherwise quiet (about 40 s once built)
file-events: cargo-test-file-events app-test-file-events

# Run Rust tests with coverage. Through nextest for the same reason as
# `cargo-test`; coverage is identical either way.
cargo-test-cov:
    {{scrubbed_env}} cargo llvm-cov nextest {{tests_without_home}} --workspace --manifest-path {{manifest}} --html --output-dir rust-coverage-html --fail-under-lines 65

# Repeat the Rust workspace under coverage the way CI runs it (`just flake-hunt-cov 5`)
flake-hunt-cov runs="10":
    #!/usr/bin/env bash
    # Hunts test_reviewdb's intermittent failure (TRUNK-180). Plain `nextest run
    # --test test_reviewdb` passes 10/10 on the runner that fails CI, so the
    # coverage instrumentation and the workspace-wide concurrency are both part
    # of the condition and neither can be dropped to make this cheaper.
    set -uo pipefail
    failures=0
    for i in $(seq {{runs}}); do
        if ! {{scrubbed_env}} cargo llvm-cov nextest {{tests_without_home}} --workspace \
            --manifest-path {{manifest}} --no-fail-fast \
            >/tmp/flake-cov-$i.log 2>&1; then
            failures=$((failures + 1))
            echo "::group::coverage run $i failed"
            cat /tmp/flake-cov-$i.log
            echo "::endgroup::"
        fi
    done
    echo "{{runs}} coverage runs, $failures failed"
    if [ "$failures" -ne 0 ]; then
        echo "::error::the workspace failed $failures time(s) over {{runs}} coverage runs; read TRUNK-180 (backlog task 180 --plain) before investigating, it records what is already ruled out."
        exit 1
    fi

# Run frontend tests
vitest:
    bun run test

# Run frontend tests with coverage
vitest-cov:
    bun run test -- --coverage.enabled

# Drive the assembled app headlessly: the real Svelte tree against a real Rust backend
app-test:
    cargo build {{workspace}} --example app_host --bin trunk
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_CLI="{{target}}/debug/trunk" bun run test:app --exclude {{file_event_app_tests}}

# The application harness tests that wait on file events (`file_event_app_tests`)
app-test-file-events:
    cargo build {{workspace}} --example app_host --bin trunk
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_CLI="{{target}}/debug/trunk" bun run test:app {{file_event_app_tests}}

# Screenshot the graph column of the graph, stash and kitchen-sink fixtures in the real app and compare with the committed baselines (needs: bunx playwright install webkit; docs/visual-regression.md)
visual:
    cargo build {{workspace}} --example app_host --bin fixtures
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_FIXTURES="{{target}}/debug/fixtures" bun run test:visual

# Accept changed visual baselines, recording why (refuses without a reason; only at the user's direction)
visual-accept reason="":
    scripts/visual-accept.sh {{quote(reason)}}

# Repeat the frontend suites to catch a wait that only fails sometimes (`just flake-hunt 20`)
flake-hunt runs="10":
    #!/usr/bin/env bash
    set -uo pipefail
    cargo build {{workspace}} --example app_host --bin trunk
    failures=0
    for i in $(seq {{runs}}); do
        if ! TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_CLI="{{target}}/debug/trunk" bun run test:app >/tmp/flake-app-$i.log 2>&1; then
            failures=$((failures + 1))
            echo "::group::app-test run $i failed"
            cat /tmp/flake-app-$i.log
            echo "::endgroup::"
        fi
        if ! bun run test >/tmp/flake-vitest-$i.log 2>&1; then
            failures=$((failures + 1))
            echo "::group::vitest run $i failed"
            cat /tmp/flake-vitest-$i.log
            echo "::endgroup::"
        fi
    done
    echo "{{runs}} runs of each suite, $failures failed"
    if [ "$failures" -ne 0 ]; then
        echo "::error::a suite failed $failures time(s) over {{runs}} runs; a wait that fails under contention is the defect, not the runner. Read TRUNK-62 (frontend suites) and TRUNK-180 (test_reviewdb) before investigating: they record what is already ruled out."
        exit 1
    fi

# Serve the real app to a browser so its rendered DOM can be measured (jsdom has no layout)
measure:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build {{workspace}} --example app_host
    # The bridge seeds a repository before it writes the token, which takes ten
    # seconds or so, while vite is ready in under one. The page imports the
    # token with ?raw at module load and vite caches that, so a browser opening
    # early binds a missing or stale token and every request 403s until the
    # module cache is cleared. Wait for the token this run wrote before saying
    # the page is ready.
    rm -f scripts/measure/.bridge-token.txt
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" bun scripts/measure/bridge.ts &
    bunx vite --port 1420 --strictPort &
    for _ in $(seq 1 60); do
      [ -s scripts/measure/.bridge-token.txt ] && break
      sleep 1
    done
    [ -s scripts/measure/.bridge-token.txt ] || { echo "bridge did not write a token" >&2; exit 1; }
    echo "open http://localhost:1420/scripts/measure/index.html"
    wait

# ── Audits (not part of `check`) ─────────────────────

# Scan dependencies for known advisories (needs: cargo install cargo-audit)
audit:
    cargo audit --file src-tauri/Cargo.lock
    bun audit

# Report which mutations the Rust tests miss (slow; needs: cargo install cargo-mutants)
mutants *args:
    cargo mutants --manifest-path {{manifest}} -p trunk -p trunk-git -p trunk-review -p trunk-watch {{args}}

# ── Commit graph goldens ─────────────────────────────

# Accept a changed commit-graph layout, recording why (refuses without a reason)
graph-accept reason="":
    scripts/graph-accept.sh {{quote(reason)}}

# Rebuild the fixture corpus and re-capture the golden suite's committed inputs
graph-capture:
    scripts/graph-capture.sh

# Prove every captured rule input still equals a fresh capture of its repository (slow)
graph-fidelity:
    {{scrubbed_env}} GIT_CONFIG_SYSTEM=/dev/null cargo test {{tests_without_home}} {{workspace}} --test test_graph_capture -- --ignored

# Verify every recorded mutation anchor still matches its source exactly once (milliseconds)
graph-sweep-check:
    python3 scripts/graph-mutation-sweep.py --check

# Render one fixture's committed export as a viewable SVG (nothing committed)
graph-svg fixture="":
    #!/usr/bin/env bash
    set -euo pipefail
    out="$(mktemp -t trunk-graph-XXXXXX).svg"
    bun run scripts/graph-fixture-render.ts {{quote(fixture)}} > "$out"
    echo "$out" >&2
    open "$out"

# Measure mutation coverage: apply each anchor, run the four graph suites, restore (26-32 min)
graph-sweep *args="--run":
    python3 scripts/graph-mutation-sweep.py {{args}}

# ── Fixtures ─────────────────────────────────────────

# Build the fixture corpus into repos/ (every case, or the ones whose name contains an argument: `just fixtures nested`)
fixtures *cases:
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- build {{cases}}

# List the cases and what each one proves
fixtures-list:
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- list

# ── Benchmarks ───────────────────────────────────────

# Run all benchmarks
bench:
    cd src-tauri && cargo bench

# Compile-check benchmarks. `--no-run` links, so this needs a job that has
# already built the crate: in CI, only after `just cargo-test`. Next to a
# check-only job it rebuilds the dependency tree from source (187s vs 37s).
bench-check:
    cargo test {{workspace}} --benches --no-run
