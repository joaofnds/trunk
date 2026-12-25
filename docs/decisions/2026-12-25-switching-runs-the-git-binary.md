# Switching branches runs the git binary

Checking out a branch, a remote branch or a commit, and creating a branch, move the
working tree with the user's own `git switch`. Trunk reads the names and the upstream
through git2 as before, and `src-tauri/git/src/checkout.rs` is the one place that runs
the switch.

## What libgit2's checkout got wrong

Comparing it with git 2.56.1 on made repositories showed that libgit2 1.9.7's checkout:

- Deleted the folder of a submodule the other branch lacks whenever the submodule looked
  clean, and with it the ignored files, the edits `ignore = dirty` hides, and in a
  repository nested without a `.gitmodules` entry the branches that existed nowhere else.
  git leaves the folder in place.
- Refused to leave a branch when that submodule had edits, and refused to come back while
  its folder was there.
- Refused every switch in a sparse checkout when a file it leaves out differs between the
  branches, and said that uncommitted changes were in the way.
- Kept an unfinished merge while HEAD moved to another branch, so the next commit there
  recorded that merge. `git switch` refuses, and `git checkout` drops the merge.
- Ran no `post-checkout` hook and no filter that needs a program, so Git LFS files arrived
  as their pointers and git-crypt files stayed encrypted.

A workaround for the submodule cases alone took a module of its own. The filters and the
hook have no workaround, because libgit2 runs neither.

It was also slower. In a repository of 100,000 files on an M5 Pro, with a warm cache:

| Files that differ | libgit2 | `git switch` |
|---|---|---|
| 1 | 319 to 369 ms | 97 to 104 ms |
| 5,000 | 1,010 to 1,630 ms | 498 to 629 ms |

## Why this fits the rule on the git binary

AGENTS.md allows a new git subprocess for the reason commit and merge run one, that it
runs the repository's hooks and behaves as the user's terminal does. A switch runs
`post-checkout` and the filters `.gitattributes` names, and both are programs the user
chose.

## Why `git switch` and not `git checkout`

`git switch` takes only a branch or a commit, so a branch named like a file needs no
separator, and it refuses while a merge, a rebase, a cherry-pick or a revert is
unfinished. It needs git 2.23, released in August 2019. An older git answers that it has
no such command, and Trunk shows that answer.

git reads a branch whose name starts with a dash as an option, and would act on `-Cmain`
by moving `main`. `git branch` refuses to make such a branch, but a repository can hold
one, so Trunk refuses to switch to it. `--end-of-options` would let the others through and
still read a branch named `-` as the one checked out before.

## When the hook fails

git runs `post-checkout` after everything is checked out, and exits with the hook's code.
Trunk reads HEAD to tell that from a refusal. It then says that the branch is checked out
and shows what the hook printed, and a branch created from a remote one still gets its
upstream.

## What the established clients do

Checked 2026-12-25. All four run the user's git, with `git checkout`:

- VS Code (https://raw.githubusercontent.com/microsoft/vscode/main/extensions/git/src/git.ts,
  `checkout`)
- GitHub Desktop
  (https://raw.githubusercontent.com/desktop/desktop/development/app/src/lib/git/checkout.ts)
- lazygit
  (https://raw.githubusercontent.com/jesseduffield/lazygit/master/pkg/commands/git_commands/branch.go)
- Zed (https://raw.githubusercontent.com/zed-industries/zed/main/crates/git/src/repository.rs,
  `change_branch`)
