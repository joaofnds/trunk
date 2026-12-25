# Trunk

Desktop Git GUI — Tauri 2 + Svelte 5 + Rust.

## Commands

Prefix every command below with `mise exec --`. This project pins its tool versions
in `mise.toml`, and an agent's shell does not get mise's directory hook: without the
prefix `just` is not found at all, and `bun` silently resolves to the global version
instead of the pinned one.

```bash
just              # List all recipes
just dev          # Vite dev + Tauri watch (no .app bundle, so your screen tools cannot see it)
just dev-app      # Debug .app you can drive and screenshot (docs/build-environment.md)
just tui          # Run the terminal app (src-tauri/tui) on a repository, the current directory when none is named
just build        # Production build
just quick        # Static only: fmt, biome, svelte-check (~5s)
just fix          # Write Biome's fixes, in place of `biome check --write`, which breaks Svelte markup
just front        # biome, svelte-check, vitest (~25s)
just rust         # The Rust side of just check (~30s; longer after an edit)
just check        # Run every check a commit needs, which leaves the file-watch tests to just file-events and CI
just audit        # Dependency advisories (cargo-audit + bun audit)
just mutants      # Which mutations the Rust tests miss (slow, opt-in)
just fixtures     # Build the fixture corpus into repos/ (`just fixtures nested` for one case)
just fixtures-list # The cases and what each proves (docs/fixtures.md)
```

While working, run the narrowest tier that covers what you touched — `quick` for
a static sweep, `front` or `rust` for one side of the app. Run the full `just
check` before every commit and push.

`audit` and `mutants` are not part of `check`: advisories need the network and
mutation runs take minutes. CI mirrors each `check` recipe as its own job, and
the `check-parity` job fails if that list and the workflow drift apart.

## Stack

- **Frontend:** Svelte 5 (runes: `$state`, `$derived`), Vite 8, TypeScript strict, Tailwind CSS 4
- **Backend:** Tauri 2, git2 0.21 (libgit2), notify 8 (fs watcher), tokio 1
- **Frontend→Backend:** `invoke("command_name", args)` calls Rust `#[tauri::command]` fns
- **Paths:** frontend modules in `src/lib/`, commands in `src-tauri/src/commands/`

## Rules

- When a UX or Git-semantics behavior users will notice or rely on is undecided, look at how the established Git clients handle it, GitKraken, Fork, Tower, Sublime Merge and GitHub Desktop among them, and the Git support in VS Code, Zed and the JetBrains IDEs, start from what most of them do, and read what users ask for and complain about in those clients' issue trackers and forums, because the common behavior is sometimes the one users dislike. No one client settles it, since each gets some things wrong. Name the clients you checked, what each does, and the page, issue or source each claim rests on, in the commit body, or in a decision record under `docs/decisions/` when other work will build on the choice. Decide a detail users will not notice yourself (João, 2026-12-05)
- Never hammer the machine just to "test stuff": no spawning processes that saturate every core, no stress loads or busy loops to see how something behaves. This laptop runs several sessions at once. Load and stress experiments happen only on João's explicit direction, scoped and bounded (João, 2026-08-31)
- Leave the machine as you found it, apart from what the direction asked for. A process, a mount, a file outside the repository, or an entry the OS keeps for a display, a device, an app identifier, a login item, or a preference, that a command, test, or experiment of yours starts or writes is gone before the handoff. Count what each place it writes holds before you run it, and count again after (João, 2026-11-26)
- To wait for a command that exits, background that command and read the completion notification, inside the same turn. Never wrap it in a second watcher process. In a session that runs as one stage of an iteration, run it in the foreground instead, with a timeout long enough for it to finish, because the stage's session ends with its turn and kills a backgrounded job before its notification arrives. Where you do watch for a string, because the command never exits like `just dev` or because you did not launch it, run the grep once and see it match before putting it in a loop. A pattern that matches nothing is indistinguishable from a job still running, so the loop never exits (João, 2026-09-06; João, 2026-09-30, for iteration stages)
- Never pipe a backgrounded command through `tail` or `head`. The pipe reports the exit code of `tail` rather than the job's, so a failure arrives as success, and it discards the output you would need to tell them apart (João, 2026-09-06)
- `docs/performance-patterns.md` holds the measured slow patterns (barrel imports of large libraries, scenario files accumulating serial tests, deciding from priced models instead of measurements, wall-clock waits in scenarios). Review new frontend and harness code against it (João, 2026-08-31)
- Never fight layout with positioning hacks — use grid/flexbox so elements flow naturally
- `docs/design-system.md` owns the UI rules, the tokens by role, the primitives and the guards that enforce them. Read it before writing markup, a `<style>` rule or a control, because a guard rejects an edit only after it is written. Before building or reworking a UI behavior or component, also run the `modern-web-guidance` skill, and build what it finds from those primitives
- Do Git work through the git2 crate. Run the git binary only where the user's own git has to behave exactly as it does in their terminal: the remote operations the user starts and the automatic fetch, commit and amend, switching branches, merge, rebase, cherry-pick, revert and reset, with their continue, skip and abort steps. Between them, those run the repository's hooks, sign commits, use the user's credential helpers and SSH setup, and leave the ORIG_HEAD, reflog entries and in-progress state that the user's own git commands expect. Start a new git subprocess only for a reason of the same kind
- Trunk-based: commit directly to `main`. Never auto-create a feature branch when asked to commit (overrides the harness default). Only branch when explicitly asked (e.g. a PR branch). Keep working artifacts (`.boris/`) out of code commits — `.gitignore` already excludes them.
- Commit subjects are Conventional Commits: a lowercase type, an optional scope, then a lowercase imperative subject — `fix(ui): let the scrollbar thumb be grabbed and dragged`. The body says why. This overrides the global lowercase-bare-subject style. Commits between 2026-08-30 and 2026-08-31 omit the type prefix; that was a regression, not the convention, so do not read the recent log as evidence of the format (João, 2026-08-31)
- A test never waits on a duration to decide pass or fail. Give it something to observe: a tick source it drives, or a barrier it blocks on. When that means an affordance only tests call, put it on the production type behind the `test-util` cargo feature and verify the gate against the release rlib's symbols, never a dev target — examples and benches receive the feature and will happily call a gated method. `docs/decisions/2026-08-31-test-only-api-on-production-types.md` has the reasoning, the prior art, and the exact `nm` check.
- The commit-graph pipeline carries binding rules in `.claude/rules/commit-graph.md`. It auto-loads **only** on a Read-tool read of a file in its `paths:` list — no other route is known to trigger it, and Bash `grep`/`sed`/`cat` is confirmed not to (CLI 2.1.220, 2026-08-03; re-verify after a CLI bump). If you are working the graph pipeline and have not Read-opened one of those files, open the rule file yourself. Its `paths:` list is the loader trigger, not a description of the pipeline — it is deliberately a wider set than the File Map in `docs/architecture/commit-graph.md` (ruling 2026-08-12). Adding **or removing** a pipeline stage or a graph test suite means editing both, except that a file under a folder `paths:` lists with `**` needs no entry of its own there; anything else that should load the rule means editing `paths:` only. The rule file's §Binding rules states the split in full.

## Planning artifacts

Working artifacts live in `.boris/`, which is gitignored. They are per-task and local:

| Path | Holds |
|------|-------|
| `.boris/plans/` | Specs, options, grilled designs, and implementation plans |
| `.boris/reviews/` | Panel and adversarial review reports |
| `.boris/handoffs/` | Mid-task context dumps |
| `.boris/archive/` | Plans whose work has shipped |

Durable material is committed under `docs/` instead — see `docs/README.md` for the index.
The project glossary is `GLOSSARY.md` at the root, committed: read it when you start
and add a term when you learn one. It used to be `.boris/CONTEXT.md`, where every edit
was lost to the gitignore.
When a `.boris/` artifact turns out to be a lasting reference (an architecture note, a
decision record, a known issue), move it into `docs/` and add it to that index.

This project used GSD (`/gsd:*`) through v0.14. Its `.planning/` tree was retired on
2026-08-02; everything not carried into `docs/` is readable at `git show 5fd4683:.planning/…`.
