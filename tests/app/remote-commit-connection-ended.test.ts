import { execFileSync } from "node:child_process";
import {
	chmodSync,
	existsSync,
	mkdtempSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

/** A commit, then an edit no commit holds, which is what there is to commit. */
const ONE_EDIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "b\n" },
	],
};

/** A pre-commit hook in the repository at `repoPath` that holds each commit
 *  there until the test lets it go, so a connection can end while the commit
 *  it carries is under way. */
class HeldCommit {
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

/** What git says of the repository where it is kept, read without the window. */
function git(repoPath: string, ...args: string[]): string {
	return execFileSync("git", args, { cwd: repoPath, encoding: "utf8" });
}

describe("a commit whose connection to its machine ends before it is answered", () => {
	let held: HeldCommit | undefined;

	afterEach(async (context) => {
		held?.dispose();
		held = undefined;
		await teardown(context);
	});

	it("is reported over the repository as maybe made, with no toast, until it is dismissed", async () => {
		const app = await setup({ repo: ONE_EDIT, otherMachines: true });
		await app.openOnDelta("First");
		await app.staging.open();
		await app.staging.stageFile("a.txt");
		held = new HeldCommit(app.repo.path);
		await app.staging.commit("Second");
		await app.elapseUntil(
			"the commit under way on delta",
			() => held?.started() ?? null,
		);

		await app.machines.endServers();

		const reported = await app.elapseUntil("the band over the repository", () =>
			app.connectionBand.read(),
		);
		expect(reported.says).toBe(
			"The connection to delta ended before your commit was confirmed.",
		);
		expect(app.toasts()).toEqual([]);

		held.release();
		await app.elapseUntil("the commit made on delta", () =>
			app.repo.commitRows()[0] === "Second" ? true : null,
		);
		expect(git(app.repo.path, "log", "--format=%s")).toBe("Second\nFirst\n");
		expect(app.connectionBand.read()).toEqual({
			says: "The connection to delta ended before your commit was confirmed.",
			lines: [
				"It may or may not have been made. The history shows which; Trunk did not send it again.",
			],
			offers: ["Dismiss"],
		});

		await app.connectionBand.press("Dismiss");

		await app.elapseUntil("the band cleared", () =>
			app.connectionBand.read() === null ? true : null,
		);
		expect(app.toasts()).toEqual([]);
	});
});
