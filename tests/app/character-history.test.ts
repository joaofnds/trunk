import { execFileSync } from "node:child_process";
import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const WRITTEN = "const delay = 100;";
const RETRIED = "const delay = retry(100);";
const JITTERED = "const delay = retry(100 * jitter);";
/** "delay = retry(100 * jitter" on the edited line. */
const SELECTED = { from: 6, to: 32 };
/** "beta" on the line "alpha beta". */
const BETA = { from: 6, to: 10 };
const UNLISTED =
	"The staging panel does not list this change, because git ignores this file, skips it, or reads it as unchanged.";

/** A line written, then edited by a second commit, then edited again in the
 *  working tree, each file's lines ending in `eol`. Each edit only inserts,
 *  so no character could have come from two places. */
function retried(eol: string): RepoSpec {
	return {
		steps: [
			{ step: "file", path: "retry.ts", content: retryFile(WRITTEN, eol) },
			{ step: "commit", message: "write the delay" },
			{ step: "file", path: "retry.ts", content: retryFile(RETRIED, eol) },
			{ step: "commit", message: "retry the call" },
			{ step: "file", path: "retry.ts", content: retryFile(JITTERED, eol) },
		],
	};
}

function retryFile(line: string, eol: string): string {
	return ["// retry", line, "export { delay };", ""].join(eol);
}

/** Runs git in `repo` with no configuration but the repository's own. */
function git(repo: string, args: string[]): string {
	return execFileSync("git", args, {
		cwd: repo,
		encoding: "utf8",
		env: {
			...process.env,
			GIT_CONFIG_GLOBAL: "/dev/null",
			GIT_CONFIG_NOSYSTEM: "1",
		},
	});
}

function shortSha(repo: string, revision: string): string {
	return git(repo, ["rev-parse", "--short=7", revision]).trim();
}

describe("the history of characters selected on a line the working tree shows", () => {
	afterEach(teardown);

	it.each([
		{ endings: "LF", eol: "\n" },
		{ endings: "CRLF", eol: "\r\n" },
	])(
		"credits the run an unstaged edit wrote to it, and the rest to the commit that wrote each, on a file git stores with $endings",
		async ({ eol }) => {
			const app = await setup({ repo: retried(eol) });
			expect(git(app.repo.path, ["cat-file", "blob", "HEAD:retry.ts"])).toBe(
				retryFile(RETRIED, eol),
			);
			await app.repo.open();
			await app.staging.open();
			await app.staging.openFile("retry.ts");

			await app.fileHistory.historyOfCharacters(JITTERED, SELECTED);

			const written = shortSha(app.repo.path, "HEAD~1");
			const retriedIn = shortSha(app.repo.path, "HEAD");
			expect(await app.fileHistory.tracedRuns()).toEqual([
				{ text: "delay = ", by: written },
				{ text: "retry(", by: retriedIn },
				{ text: "100", by: written },
				{ text: " * jitter", by: "Unstaged" },
			]);
			expect(
				(await app.fileHistory.changes()).map((change) => change.summary),
			).toEqual(["retry the call", "write the delay"]);
			expect(app.fileHistory.uncommittedChanges()).toEqual(["Unstaged"]);
		},
	);

	it("credits characters of a file git does not track yet to Untracked", async () => {
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "README.md", content: "# retry\n" },
					{ step: "commit", message: "start the project" },
					{ step: "file", path: "notes.txt", content: "alpha beta\n" },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("notes.txt");

		await app.fileHistory.historyOfCharacters("alpha beta", BETA);

		expect(await app.fileHistory.tracedRuns()).toEqual([
			{ text: "beta", by: "Untracked" },
		]);
		expect(await app.fileHistory.says()).toBe(
			"No commit holds these characters yet.",
		);
		expect(app.fileHistory.uncommittedChanges()).toEqual(["Untracked"]);
	});

	it("says the staging panel leaves out the edit that wrote characters of a file git skips", async () => {
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "notes.txt", content: "alpha\n" },
					{ step: "commit", message: "write the notes" },
					{ step: "file", path: "notes.txt", content: "alpha beta\n" },
				],
			},
		});
		git(app.repo.path, ["update-index", "--skip-worktree", "notes.txt"]);
		await app.repo.open();
		await app.review.openPanel();
		await app.openTrackedFile("notes");

		await app.fileHistory.historyOfCharacters("alpha beta", BETA);

		expect(await app.fileHistory.tracedRuns()).toEqual([
			{ text: "beta", by: "Unstaged" },
		]);
		expect(app.fileHistory.uncommittedChanges()).toEqual(["Unstaged"]);
		expect(app.fileHistory.unlistedNotes()).toEqual([UNLISTED]);
	});
});
