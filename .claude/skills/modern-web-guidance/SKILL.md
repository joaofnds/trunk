---
name: modern-web-guidance
description: Looks up the web platform's current way to build a UI behavior or component. Use before building or reworking one, such as a dialog, popover, menu, form field, scroll effect, animation or layout. A copy change, a class tweak, a store or test edit, and Rust, Git or build tooling work skip it.
---

# Modern web guidance

Search the guides with a query of two to five words that names one UI capability
and the element it acts on, leaving out framework names and this app's component
and file names. Split a task that needs two capabilities into two searches. Search
always returns its nearest guides, so retrieve only those whose description
matches. When none matches, search once more with the plain name of the UI
element, and go on without a guide if that also misses.

```sh
mise exec -- bun run modern-web-guidance search "light dismiss dialog"
mise exec -- bun run modern-web-guidance retrieve "light-dismiss-a-dialog,dialog"
```

A long retrieve is written to a file under `$TMPDIR` whose path the command
prints. Read that file in full, then delete it, since the CLI never does.

The guides are written in plain HTML, CSS and JavaScript. Carry the platform
feature into Svelte through the primitives `docs/design-system.md` names, and
where a guide and the design system disagree, follow the design system.

Trunk renders in WebKit on macOS, where the oldest supported release ships Safari
16.4 (`docs/build-environment.md`), and in WebView2 on Windows, which keeps Chrome
current. Apply a guide's fallback for a feature outside the Baseline target in
`.mwgrc` unless its compatibility data shows support in Safari 16.4 and Chrome.

Run the CLI through `bun run`, which runs the copy `bun install` put in
`node_modules`, and when it reports `Script not found`, run
`mise exec -- bun install`. Never use `bunx` or `npx` for it, since where the
package is missing they install an unpinned copy into a global cache. Leave the
CLI's install, uninstall and update commands alone, since they fetch the
vendor's own skill through npx without a pin. Change a setting by editing
`.mwgrc`, never through the CLI's `set-allow-*` commands.
