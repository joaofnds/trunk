# Code style

How the code here is written, which check refuses code that is not, and what is left to
whoever reads it. Every check says what to write instead, so this page gives the rule and
where its check is, and a reason only where the message has none.

`just quick` runs the fast ones in about ten seconds, `just front` adds the rest of the
TypeScript ones, and `just rust` runs those of the Rust. `just check` runs all of them
before a commit, and CI runs each of its recipes on every push.

A refusal is about the code, so change the code. Where the check itself is wrong, fix the
check in the same commit and give it the case it got wrong.

## What a check refuses

### Names

| Rule | Checked by |
|------|------------|
| Names are whole words. `scripts/abbreviations.json` lists the short forms and what to write for each. | `scripts/unclear-names.ts`, `src-tauri/tests/suite/unclear_names.rs` |
| A one-letter name lives at most three lines, except `x`, `y` and `_`. | the same |
| What is caught is called `error`. | the same |
| A file is named after its concept, never `types`, `helpers`, `utils` or another kind. | `scripts/files-of-a-kind.ts` |
| One feature has one type and one exported function of each name. | `scripts/shared-names.ts` |
| A component's handlers are in lowercase, as `onjump`. | `scripts/biome/lowercase-handlers.grit` |

### Shape of a function

| Rule | Checked by |
|------|------------|
| At most 50 lines, with a limit on how tangled its branches are. | clippy, with the length in `src-tauri/clippy.toml`, and Biome's `noExcessiveLinesPerFunction` and `noExcessiveCognitiveComplexity` |
| No call hands over a bare `true` or `false`. Write a function for each choice, or a field that names it. | `scripts/bare-flags.ts`, `src-tauri/tests/suite/bare_flags.rs` |
| No call still compiles with two of its arguments swapped. | `scripts/biome/swappable-strings.grit`, `src-tauri/tests/suite/swappable_arguments.rs` |
| A chain only transforms values. Effects go in a `for` loop, and in Rust so does a step that has to choose. | `scripts/misused-steps.ts`, `src-tauri/tests/suite/chain_steps.rs` |
| An `if` whose body is on another line has braces. | `scripts/biome/unbraced-body.grit` |
| An awaited value has a name before it is used. | `scripts/biome/awaited-operand.grit`, `scripts/biome/awaited-argument.grit` |
| One field is read from its object, never through a pattern. | `scripts/biome/one-field-pattern.grit` |
| A list is copied with `Array.from`, never with a spread that stands alone. | `scripts/biome/lone-spread.grit` |
| A private member is written with `#`. Only what a constructor is handed takes the word `private`. | `scripts/keyword-privates.ts` |
| A number says what it counts. Give it a constant, a field or a place in a list, except 0, 1, 2, 100 and 1000. | `scripts/unnamed-numbers.ts`, `src-tauri/tests/suite/unnamed_numbers.rs` |

### Empty lines

| Rule | Checked by |
|------|------------|
| One after each early return, and one above each result. | `scripts/paragraph-breaks.ts`, `src-tauri/tests/suite/paragraph_breaks.rs` |
| At least one in a body of five statements or more that both names values and acts on them. | the same |

### Files

| Rule | Checked by |
|------|------------|
| A file past 300 lines holds a second concept until someone shows it does not. It may not grow by another 50 unless `scripts/ratchet.json` is raised in a commit that says why. | `scripts/long-files.ts`, through `just ratchet` |
| A Rust file opens with its modules, then imports from the standard library, from other crates and from its own, with an empty line between the groups. | `src-tauri/tests/suite/import_order.rs` |
| A Rust file reads from the top down, each helper below the function that calls it. | `src-tauri/tests/suite/reading_order.rs` |
| Rust tests are in a file of their own. | `just ratchet` |
| What a test needs besides its cases is in a file named after what it speaks of. | `just ratchet` |
| Nothing is exported that only its own file names. | `scripts/needless-exports.ts`, rustc's `unreachable_pub` |
| An optional prop is given by some of its callers and left out by others. | `src/optional-props.test.ts` |
| Folders import one way, and so do the modules of a crate. | `scripts/folder-rings.ts`, `src-tauri/tests/suite/module_layering.rs` |
| What one feature alone reads is in that feature's folder. | `scripts/one-feature-files.ts`, `scripts/helpers-of-one-feature.ts` |

### Types and failures

| Rule | Checked by |
|------|------------|
| A record is read-only, and state that changes has a class that owns the change. | `scripts/biome/readonly-members.grit` |
| No cast, except to `const` or to a type that marks a name or a key as its own. | `scripts/biome/type-assertions.grit`, clippy's `as_conversions` |
| A path in a repository is a `GitPath` or a `ShownPath`, since git allows names that are not UTF-8. | `src-tauri/tests/suite/paths_kept_as_text.rs` |
| A failure is reported, logged or answered, and a report gives the reason. | `scripts/biome/empty-catch.grit`, `scripts/biome/unexplained-failure.grit`, `scripts/dropped-promises.ts` |
| An `unwrap` in shipped Rust is on a lock. Any other says in an `expect` why it holds. | `src-tauri/tests/suite/unexplained_panics.rs` |
| The clock, the wait, the random source and the environment are handed in. | `scripts/biome/page-clock.grit`, `scripts/biome/page-random.grit`, `src-tauri/clippy.toml` |
| A silenced lint says why, on the one item. | clippy's `allow_attributes` and `allow_attributes_without_reason` |

### Comments

A comment stays where the code would be misread or silently broken without it. First try a
clearer name, a smaller function, or a page here.

| Rule | Checked by |
|------|------------|
| Each area has a limit of comment lines in a thousand, and a limit is only ever lowered. | `scripts/crowded-areas.ts`, with the limits in `scripts/code-rules.ts` |
| None cites a card, a numbered decision, a scratch path or a line number, and none has an em dash. | `just ratchet` |
| No debugging leftover ships: `dbg!`, `todo!`, `console.log`. | clippy, Biome's `noConsole` |

### Tests

| Rule | Checked by |
|------|------------|
| No branch, and no loop over rows. Each row is a case of `it.each`. | `scripts/branching-tests.ts` |
| A group takes the function or component it tests, not its quoted name. | `scripts/quoted-subjects.ts`, `scripts/unnamed-subjects.ts` |
| A title says what happens, with no `should` and no full stop. | `scripts/hedged-titles.ts` |
| No mocked module or callback. Write a Fake. | `just ratchet` |
| No wait of a guessed length. Wait for what the test can see. | `just ratchet` |
| An element is found by its role, its name or a data attribute, never by a class. | `just ratchet` |

The rules for markup and styles are in [design-system.md](design-system.md).

## What only a reader can judge

No check sees these, so look for them when you read a diff back.

- Whether a name is the right word, and not only a whole one. The words of the field are in
  [../GLOSSARY.md](../GLOSSARY.md).
- Whether a comment earns its place. The check counts them and cannot read them.
- Whether two pieces of code hold the same knowledge.
- Whether an argument that may be absent picks between two behaviors, which are two
  functions.
- Whether an error dropped with `let _ =` would change what the user sees. Then it is
  handed on.
- Whether an id or a name of the domain that stands alone as plain text needs a type of its
  own. The check refuses two side by side and lets one pass.
- Whether a branch inside a callback in TypeScript would read better as a function with a
  name.
- Whether a test fails when what it names breaks. `just mutants` answers for the Rust.
- Whether a loop in a Rust test goes over written rows, which are a test each.

## How to add a check

When a reader has to point the same thing out twice, a check takes it over.

1. Pick the narrowest place that sees it. A lint that clippy or Biome already has goes in
   `src-tauri/Cargo.toml` or `biome.json`. The shape of one expression in TypeScript or
   Svelte is a pattern in `scripts/biome/`, tested on a file that breaks it and one that
   does not. A rule that needs more of the file, or of all files, is a function in
   `scripts/` over `CodeFile`, listed in `scripts/code-rules.ts`, so each file is parsed
   once for all of them. In Rust it is a module of `src-tauri/tests/suite/` over the files
   `shipped_code.rs` lists.
2. Write the message for someone who has never read this page: what goes wrong, and what to
   write instead.
3. Bring the code to the rule in the same commit. Only where that is too much at once does
   the rule go in `scripts/ratchet.ts`, which records what is left and refuses any more.
4. Break the rule on purpose once and see it refused.
5. Add its row here.
