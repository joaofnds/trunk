import { execFileSync } from "node:child_process";
import { cpSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** What the native paths run on. */
export interface Repositories {
	/** The one the instance starts on. Its branch `feature` is checked out in
	 *  `worktree`, stopped partway through an interactive rebase, its `spare` is
	 *  held by nothing, and its `main` is a commit ahead of both, since Undo
	 *  refuses a root commit. */
	readonly repo: string;
	readonly worktree: string;
	/** The one Open Repository opens. */
	readonly other: string;
}

/** Writes the repositories under `work`, `other` as a copy of `fixture`. */
export function seedRepositories({
	work,
	fixture,
}: {
	readonly work: string;
	readonly fixture: string;
}): Repositories {
	const repo = join(work, "repo");
	const worktree = join(work, "worktree");
	const other = join(work, "other");

	git(work, "init", "--quiet", "--initial-branch=main", repo);
	writeFileSync(join(repo, "f"), "a\n");
	git(repo, "add", "f");
	commit(repo, { message: "base" });
	git(repo, "branch", "feature");
	git(repo, "branch", "spare");
	writeFileSync(join(repo, "f"), "b\n");
	git(repo, "add", "f");
	commit(repo, { message: "main one" });

	git(repo, "worktree", "add", "--quiet", worktree, "feature");
	writeFileSync(join(worktree, "g"), "c\n");
	git(worktree, "add", "g");
	commit(worktree, { message: "feature one" });
	stopInARebase(worktree);

	cpSync(fixture, other, { recursive: true });

	return { repo, worktree, other };
}

export function git(cwd: string, ...args: readonly string[]): string {
	return execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
}

/** The commits are unsigned, as the fixture corpus's are, since a signing key's
 *  passphrase prompt would draw on the operator's screen. */
const UNSIGNED = ["-c", "commit.gpgsign=false"];

function commit(repo: string, { message }: { readonly message: string }): void {
	git(repo, ...UNSIGNED, "commit", "--quiet", "-m", message);
}

function stopInARebase(worktree: string): void {
	execFileSync(
		"git",
		[...UNSIGNED, "rebase", "--quiet", "--interactive", "HEAD"],
		{
			cwd: worktree,
			env: { ...process.env, GIT_SEQUENCE_EDITOR: "echo break >" },
		},
	);
}
