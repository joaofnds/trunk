set shell := ["bash", "-euo", "pipefail", "-c"]

# Sessions inherit whatever RUSTUP_TOOLCHAIN their startup environment computed
# (mise, shell profile, none), which has run the gate on three different
# compilers against one shared target dir, and every switch rebuilds the world.
# Drop it so every recipe resolves through rust-toolchain.toml.
unexport RUSTUP_TOOLCHAIN

manifest := "src-tauri/Cargo.toml"
# Cargo resolves features across the packages one command selects, and the terminal app
# turns on rustix and mio features the application leaves off. A recipe that builds
# what the gate builds selects the whole workspace and picks its targets by name, so it
# reuses the gate's build instead of compiling a second copy beside it.
workspace := "--workspace --manifest-path " + manifest
linux := "x86_64-unknown-linux-gnu"
windows := "x86_64-pc-windows-msvc"
# Cargo's output root, honouring CARGO_TARGET_DIR the way cargo itself does.
target := env("CARGO_TARGET_DIR", justfile_directory() / "src-tauri/target")

# On macOS the build and the rest of the suite write enough files that fseventsd falls
# behind, and a watch started during that backlog, or up to two minutes after it, can
# receive nothing for longer than a test waits. So `just check` leaves these tests to `just
# file-events` and CI, and a test that starts a watch belongs in one of these filters.
file_event_tests := "(binary(suite) & test(/^(watcher|serve|background_fetch)::/)) | (package(trunk-tui) & test(/^watch::/))"
file_event_app_tests := "tests/app/remote-changes.test.ts tests/app/remote-commit-connection-ended.test.ts tests/app/remote-server-replaced.test.ts"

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

# It compiles into a target dir of its own, so building with the drive route on and then
# without it rebuilds nothing in the shared one.
# Build the drive instance an agent starts and drives through commands, no screen tools (scripts/drive/drive.ts)
drive-build: target-sweep
    TAURI_ENV_PLATFORM=darwin VITE_TRUNK_DRIVE=1 bunx vite build --outDir dist-drive --emptyOutDir
    TAURI_CONFIG="$(cat tauri.drive.conf.json)" cargo build --manifest-path {{manifest}} --target-dir "{{target}}/drive-build" --bin trunk --features drive,tauri/custom-protocol
    rm -f "{{target}}/debug/trunk-drive"
    cp "{{target}}/drive-build/debug/trunk" "{{target}}/debug/trunk-drive"
    # WebKit keeps folders under the binary's signing name, which the linker makes new with each build.
    codesign --force --sign - --identifier com.joaofnds.trunk.drive "{{target}}/debug/trunk-drive"

# Drive two instances at once on copies of a fixture repository, and check that neither touches the other's files, stops drawing while covered or becomes the active application
drive-smoke: drive-build
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- build graph-lanes
    mkdir -p "{{target}}/drive"
    swiftc -O scripts/drive/activations.swift -o "{{target}}/drive/activations"
    bun scripts/drive/smoke.ts "{{target}}/debug/trunk-drive" repos/graph-lanes/02-local-ahead-no-remote "{{target}}/drive/activations"

# Drive one instance through the native paths (mouse, typing, menus, dialogs, the folder picker, the window, a restart) and check it never became the active application
drive-native: drive-build
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- build graph-lanes
    mkdir -p "{{target}}/drive"
    swiftc -O scripts/drive/activations.swift -o "{{target}}/drive/activations"
    bun scripts/drive/native.ts "{{target}}/debug/trunk-drive" repos/graph-lanes/02-local-ahead-no-remote "{{target}}/drive/activations"

# Dev server with performance instrumentation on (samples: /tmp/trunk-perf/samples.jsonl)
perf: target-sweep
    VITE_PERF=1 bun run tauri dev -c tauri.dev.conf.json

# Per-operation timing distributions from the last `just perf` session (`just perf-report 100` also lists each sample at or over 100ms)
perf-report over="":
    bun run scripts/perf-report.ts {{ if over == "" { "" } else { "--over " + over } }}

# Production build
build: target-sweep
    bun run tauri build

# Remove build output no build has read for two days, and the compiler's incremental caches from before Cargo.lock last changed, since Cargo keeps every superseded build and each release bump supersedes the app (milliseconds)
target-sweep:
    python3 scripts/target_sweep.py "{{target}}" src-tauri/Cargo.lock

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
    # retry must not re-commit on top of it, so recognize the state and refuse.
    head_subject="$(git log -1 --format=%s)"
    if [[ "$head_subject" == "chore(release): bump version to "* ]]; then
        stuck_version="${head_subject#chore(release): bump version to }"
        if [ -z "$(git tag --points-at HEAD --list "v${stuck_version}")" ]; then
            echo "::error::HEAD is already a bump commit for ${stuck_version} with no v${stuck_version} tag on it, so a prior run committed and never tagged. Tag it by hand (git tag v${stuck_version}) or reset past it before retrying." >&2
            exit 1
        fi
    fi
    just release-checks
    # scripts/release.ts's requireIncrement also rejects a non-x.y.z shape,
    # but that check only runs after this line, so quote() here is what keeps
    # a shell metacharacter in {{ version }} from being interpreted below.
    bun run scripts/release-apply.ts {{ quote(version) }}
    # Named, because another session can stage a file while the checks above run.
    git commit -m {{ quote("chore(release): bump version to " + version) }} -- package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
    git tag {{ quote("v" + version) }}

# What a release needs that `just check` leaves out: the advisory scan, which needs the network, and the drive checks, which launch the app (needs macOS)
release-checks: audit drive-smoke drive-native

# ── Checks ───────────────────────────────────────────

# Static checks only, with no compile and no tests (~10s)
quick: guards fmt biome svelte-check

# Everything that touches the frontend (~35s)
front: biome svelte-check vitest

# The Rust side of `just check` (~40s, more after an edit)
rust: guards fmt clippy clippy-shipped crates-alone clippy-linux clippy-windows cargo-test

# Run every check a commit needs, the ones that take milliseconds first. The file-watch tests are left to `just file-events` and CI
check: guards fmt biome svelte-check clippy clippy-shipped crates-alone clippy-linux clippy-windows cargo-test vitest app-test visual

# The checks that only read the repository's files, every scripts/test_*.py among them (~3s)
guards: contrast ratchet code-rules graph-sweep-check
    cd scripts && python3 -m unittest

# No file gains a mocked module or callback, a wait of a guessed length, a lookup by class name, a helper declared among tests, an error of its own for a repository that is not open, a comment citing a card, a numbered document, a scratch path or a line number, or 50 more lines past its first 300; scripts/ratchet.json holds what is left (milliseconds)
ratchet:
    bun scripts/ratchet.ts

# The style of the code that Biome and clippy cannot check: its names, flags, chains, empty lines, tests and comments (~2s)
code-rules:
    bun scripts/code-rules.ts

# Every audited text/background pair in src/tokens.css still clears its WCAG target; `just contrast --all` lists each ratio (milliseconds)
contrast *flags:
    bun scripts/contrast/contrast.ts {{flags}}

# Check Rust formatting
fmt:
    cargo fmt --all --manifest-path {{manifest}} --check

# `biome ci` colors every letter on its own even where nothing shows color, which
# makes a refusal in a log three times as long.
# Lint & format with Biome
biome:
    bunx biome ci --error-on-warnings $([ -t 2 ] || echo --colors=off) .

# Separate passes, because `biome check --write` (2.5.14) rewrites expressions
# inside Svelte markup into code Svelte cannot parse, while the format, lint and
# import passes each leave the markup alone. A lint fix can put imports out of order,
# and both can leave a line only the format pass wraps, so they run in that order. The
# perl filter drops tracked files deleted from the worktree, which Biome would report as
# an internal error.
# Apply Biome's formatting, safe lint fixes and import order in place
fix:
    bunx biome lint --write .
    git ls-files --cached --others --exclude-standard -z '*.ts' '*.js' '*.mjs' '*.svelte' | perl -0ne 'chomp; print "$_\0" if -e' | xargs -0 bunx biome check --write --formatter-enabled=false --linter-enabled=false
    bunx biome format --write .

# Type check everything, what ships against the oldest supported Safari, and the scripts
svelte-check:
    bun run check

# The drive route reaches into AppKit, so it builds on macOS alone.
# Clippy the code and its tests, with the drive route on so its feature-gated module is linted too
clippy: target-sweep
    cargo clippy --workspace --manifest-path {{manifest}} --all-targets {{ if os() == "macos" { "--features trunk/drive" } else { "" } }} -- -D warnings

# The app's dev-dependencies on trunk-git and trunk-review turn `test-util` on for every
# target `clippy` builds, so without this recipe code that reads a `test-util`-gated
# field from ungated code passes `just check` and fails only at `tauri build`.
# Clippy the configuration that ships
clippy-shipped: target-sweep
    cargo clippy --workspace --manifest-path {{manifest}} --lib --bins -- -D warnings

# Selecting the whole workspace turns on, for every crate, each feature any other crate
# asks for, so a crate whose tests use a feature it does not declare passes every other
# recipe and fails for whoever runs `cargo nextest run -p` on it. The target dir of its
# own keeps the second copy of the crates that resolve differently out of the gate's.
# Check that each crate's tests compile with that crate alone selected (~3s, more after an edit)
crates-alone: target-sweep
    #!/usr/bin/env bash
    set -euo pipefail
    members=$(cargo metadata --no-deps --format-version 1 --manifest-path {{manifest}} | python3 -c 'import json, sys; print(*(package["name"] for package in json.load(sys.stdin)["packages"]))')
    for member in $members; do
        cargo check --tests --manifest-path {{manifest}} --target-dir "{{target}}/alone-build" -p "$member"
    done

# Clippy what ships on Linux and every test, from any machine, in the two configurations of `clippy` and `clippy-shipped`
clippy-linux: target-sweep (clippy-for "linux" linux "--all-targets") (clippy-for "linux" linux "--lib --bins")

# Clippy what ships on Windows and the tests CI runs there, from any machine. The terminal app and the fixture corpus are Unix only
clippy-windows: target-sweep (clippy-for "windows" windows "--exclude trunk-fixtures --exclude trunk-tui --lib --bins --test windows")

# Clippy links nothing, so the C libraries of another system need only tools that
# write empty files.
[private]
clippy-for system triple selection:
    #!/usr/bin/env bash
    set -euo pipefail
    rustup --quiet target add {{triple}}
    for tool in CC CXX AR RC PKG_CONFIG; do
        export "${tool}_{{replace(triple, '-', '_')}}={{justfile_directory()}}/scripts/build-tools-stand-in.sh"
    done
    PKG_CONFIG_ALLOW_CROSS=1 cargo clippy {{workspace}} \
        --target-dir "{{target}}/{{system}}-build" --target {{triple}} {{selection}} -- -D warnings

# Write what every command takes and answers with and what every event carries, from the Rust types (src/lib/command-arguments.ts, src/lib/command-replies.ts, src/lib/event-payloads.ts)
command-types: target-sweep
    TRUNK_WRITE_COMMAND_TYPES=1 cargo nextest run --workspace --manifest-path {{manifest}} -E 'test(/^commands::registry::typescript::/)'

# No `--doc` line, since there are no runnable doctests and the rustdoc pass alone
# takes about 8s. `doctest_guard.rs` fails if that stops being true.
# Run Rust tests but those that wait on file events, or the ones whose path holds a name given (`just cargo-test branches::rename`)
[positional-arguments]
cargo-test *names: target-sweep
    cargo nextest run --workspace --manifest-path {{manifest}} -E 'not ({{file_event_tests}})' "$@"

# The Rust tests that wait on file events (`file_event_tests`), which CI's macOS job runs before the rest
cargo-test-file-events: target-sweep
    cargo nextest run --workspace --manifest-path {{manifest}} -E '{{file_event_tests}}'

# Every test that waits on file events, which `just check` leaves out. Run it with the machine otherwise quiet (about 40 s once built)
file-events: cargo-test-file-events app-test-file-events

# Run Rust tests with coverage
cargo-test-cov: target-sweep
    cargo llvm-cov nextest --workspace --manifest-path {{manifest}} --html --output-dir rust-coverage-html --fail-under-lines 88

# Run frontend tests, or the files whose path holds a name given (`just vitest src/lib/graph`)
[positional-arguments]
vitest *names:
    bun run test "$@"

# Run frontend tests with coverage
vitest-cov:
    bun run test -- --coverage.enabled

# Drive the assembled app headlessly: the real Svelte tree against a real Rust backend (name test files to run only those, after the same build)
app-test *files: target-sweep
    cargo build {{workspace}} --example app_host --bin trunk
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_CLI="{{target}}/debug/trunk" bun run test:app {{prepend("--exclude ", file_event_app_tests)}} {{files}}

# The application harness tests that wait on file events (`file_event_app_tests`)
app-test-file-events: target-sweep
    cargo build {{workspace}} --example app_host --bin trunk
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_CLI="{{target}}/debug/trunk" bun run test:app {{file_event_app_tests}}

# Screenshot the graph column of the graph, stash and kitchen-sink fixtures in the real app and compare with the committed baselines (name test files to run only those; needs: bunx playwright install webkit; docs/visual-regression.md)
visual *files: target-sweep
    cargo build {{workspace}} --example app_host --bin fixtures
    TRUNK_APP_HOST="{{target}}/debug/examples/app_host" TRUNK_FIXTURES="{{target}}/debug/fixtures" bun run test:visual {{files}}

# Accept every changed visual baseline, recording why (refuses without a reason; only at the user's direction)
visual-accept reason="":
    scripts/visual-accept.sh {{quote(reason)}}

# Accept a changed baseline of the design catalog alone, recording why (refuses without a reason; only for a change the user directed)
catalog-accept reason="":
    scripts/catalog-accept.sh {{quote(reason)}}

# Serve the real app to a browser so its rendered DOM can be measured (jsdom has no layout)
measure: target-sweep
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build {{workspace}} --example app_host
    source scripts/measure/serve.sh
    trap stop_serving EXIT
    serve_app "{{target}}/debug/examples/app_host"
    echo "open http://localhost:1420/scripts/measure/index.html"
    wait

# Chrome's full build leaves a folder in the user's temporary directory on every run and rewrites a preference, so the run takes the headless shell.
# Bombadil leaves the browser's profile in TMPDIR when it finds a violation, so the run has a temporary folder of its own.
# A page that stops working shows Vite's error overlay, and a click on one of its links opens a file in the editor Vite finds running, so the run names `true` as the editor and stops at the first violation.
# Use the real app at random in headless Chromium and report what breaks (not part of `check`; needs: bunx playwright install --only-shell chromium; docs/application-harness.md)
bombadil limit="60s": target-sweep
    #!/usr/bin/env bash
    set -euo pipefail
    chromium=$(bunx playwright install --dry-run --only-shell chromium | awk '/Install location:/ && !seen++ { sub(/^ *Install location: */, ""); print }')
    CHROME=$(find "$chromium" -type f -name chrome-headless-shell -print -quit 2> /dev/null || true)
    [ -n "$CHROME" ] || { echo "Playwright's headless Chromium is not installed. Install it once with: mise exec -- bunx playwright install --only-shell chromium" >&2; exit 1; }
    cargo build {{workspace}} --example app_host
    TMPDIR=$(mktemp -d)
    export CHROME TMPDIR LAUNCH_EDITOR=true
    source scripts/measure/serve.sh
    trap 'stop_serving; rm -rf "$TMPDIR"' EXIT
    serve_app "{{target}}/debug/examples/app_host"
    bunx bombadil browser test --chrome-variant headless-shell --width 1280 --height 800 --time-limit {{quote(limit)}} --exit-on-violation --output-path tests/bombadil/last-run.trace --output-path-overwrite http://localhost:1420/scripts/measure/index.html tests/bombadil/specification.ts

# ── Audits (not part of `check`) ─────────────────────

# Scan dependencies for known advisories
audit: cargo-audit bun-audit

# Scan the Rust dependencies for known advisories (needs: cargo install cargo-audit)
cargo-audit:
    cargo audit --file src-tauri/Cargo.lock

# Scan the JavaScript dependencies for known advisories
bun-audit:
    bun audit

# cargo-mutants builds a copy of src-tauri alone, outside the reach of .cargo/config.toml, so it is named.
# Its runner is nextest, since `cargo test` shares one process between tests and one of them limits the size of every file its process writes.
# A mutation that hangs or crashes a test kills it before it removes its repository, so the run has a temporary folder of its own.
# Report which mutations the Rust tests miss (slow; needs: cargo install cargo-mutants)
[positional-arguments]
mutants *args:
    #!/usr/bin/env bash
    set -euo pipefail
    TMPDIR=$(mktemp -d)
    export TMPDIR
    trap 'rm -rf "$TMPDIR"' EXIT
    cargo mutants --test-tool nextest --cargo-arg=--config="{{justfile_directory()}}/.cargo/config.toml" --manifest-path "{{manifest}}" -p trunk -p trunk-git -p trunk-review -p trunk-watch "$@"

# ── Commit graph goldens ─────────────────────────────

# Accept a changed commit-graph layout, recording why (refuses without a reason)
graph-accept reason="":
    scripts/graph-accept.sh {{quote(reason)}}

# Rebuild the fixture corpus and re-capture the golden suite's committed inputs
graph-capture:
    scripts/graph-capture.sh

# Prove every captured rule input still equals a fresh capture of its repository, as the Rust tests do on every run
graph-fidelity:
    GIT_CONFIG_SYSTEM=/dev/null scripts/graph-tests.sh fidelity

# Verify every recorded mutation anchor still matches its source exactly once (milliseconds)
graph-sweep-check:
    python3 scripts/graph-mutation-sweep.py --check

# Render one fixture's committed export as a viewable SVG (nothing committed)
graph-svg fixture="":
    #!/usr/bin/env bash
    set -euo pipefail
    out="${TMPDIR:-/tmp}/trunk-graph-"{{quote(fixture)}}.svg
    bun run scripts/graph-fixture-render.ts {{quote(fixture)}} > "$out"
    echo "$out" >&2
    open "$out"

# Measure mutation coverage: apply each anchor, run the graph suites, restore (about 3 min)
graph-sweep *args="--run":
    python3 scripts/graph-mutation-sweep.py {{args}}

# ── Fixtures ─────────────────────────────────────────

# Build the fixture corpus into repos/ (every case, or the ones whose name contains an argument: `just fixtures nested`)
fixtures *cases: target-sweep
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- build {{cases}}

# List the cases and what each one proves
fixtures-list: target-sweep
    cargo run --quiet --manifest-path {{manifest}} -p trunk-fixtures -- list

# ── Benchmarks ───────────────────────────────────────

# Run all benchmarks
bench: target-sweep
    cd src-tauri && cargo bench

# `--no-run` links, so CI runs this only after `just cargo-test` has built the crate.
# Next to a check-only job it rebuilds the dependency tree from source (187s against 37s).
# Compile-check benchmarks
bench-check: target-sweep
    cargo test {{workspace}} --benches --no-run
