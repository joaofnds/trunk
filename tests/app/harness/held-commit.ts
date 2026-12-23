import {
	chmodSync,
	existsSync,
	mkdtempSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** A pre-commit hook in the repository at `repoPath` that holds each commit
 *  there until the test lets it go, so a connection can end while the commit
 *  it carries is under way. */
export class HeldCommit {
	readonly #directory = mkdtempSync(join(tmpdir(), "trunk-held-commit-"));
	readonly #started = join(this.#directory, "started");
	readonly #released = join(this.#directory, "released");

	constructor(repoPath: string) {
		const hook = join(repoPath, ".git", "hooks", "pre-commit");
		writeFileSync(
			hook,
			`#!/bin/sh\n: > "${this.#started}"\nwhile [ -d "${this.#directory}" ] && [ ! -e "${this.#released}" ]; do sleep 0.05; done\n`,
		);
		chmodSync(hook, 0o755);
	}

	started(): true | null {
		return existsSync(this.#started) ? true : null;
	}

	release(): void {
		writeFileSync(this.#released, "");
	}

	/** Removes the hook's files, which lets a commit still held go too. */
	dispose(): void {
		rmSync(this.#directory, { recursive: true, force: true });
	}
}
