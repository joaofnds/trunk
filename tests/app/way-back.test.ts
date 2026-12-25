import { afterEach, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { openReviewLinking } from "./harness/review-linking.js";

const FILE = "main.txt";
const OTHER = "other.txt";

const THREE_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "one\n" },
		{ step: "commit", message: "add" },
		{ step: "file", path: FILE, content: "two\n" },
		{ step: "file", path: OTHER, content: "other\n" },
		{ step: "commit", message: "change" },
		{ step: "file", path: FILE, content: "three\n" },
		{ step: "commit", message: "change again" },
	],
};

afterEach(teardown);

it("goes back to the diff whose comment links a commit", async () => {
	const { app, hash } = await openReviewLinking();
	await app.threads.openCommitLink(hash);
	await expect.poll(() => app.commitDetail.summary()).toBe("Original");

	app.wayBack.pressMouseBack();

	await expect.poll(() => app.commitDetail.summary()).toBe("Fix");
	await expect.poll(() => app.staging.addedLines()).toEqual(["after"]);
});

it("goes forward again to a version of a file from the diff under it", async () => {
	const app = await setup({ repo: THREE_COMMITS });
	await app.repo.open();
	await app.repo.selectCommit("change again");
	await app.commitDetail.openFile(FILE);
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add");
	await app.fileHistory.version();
	app.wayBack.pressMouseBack();
	await expect.poll(() => app.fileHistory.marked()).toEqual(["change again"]);

	app.wayBack.pressMouseForward();

	await expect.poll(() => app.fileHistory.marked()).toEqual(["add"]);
	const version = await app.fileHistory.version();
	expect(version.lines).toEqual(["one"]);
});

it("follows the parent of a version's commit to the graph, and goes back to the version", async () => {
	const app = await setup({ repo: THREE_COMMITS });
	await app.repo.open();
	await app.repo.selectCommit("change again");
	await app.commitDetail.openFile(FILE);
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("change");
	await app.fileHistory.versionCommit();

	await app.commitDetail.followParent();
	await expect.poll(() => app.repo.selectedInShownGraph()).toBe("add");
	app.wayBack.pressMouseBack();

	await expect.poll(() => app.fileHistory.marked()).toEqual(["change"]);
	const version = await app.fileHistory.version();
	expect(version.lines).toEqual(["two"]);
});

it("goes back to the file the file finder replaced", async () => {
	const app = await setup({ repo: THREE_COMMITS });
	await app.repo.open();
	await app.repo.selectCommit("change again");
	await app.commitDetail.openFile(FILE);
	await expect.poll(() => app.fileHistory.shownPath()).toBe(FILE);
	await app.events.fileHistoryChosen();
	await app.fileHistory.findFile(OTHER);
	await expect.poll(() => app.fileHistory.shownPath()).toBe(OTHER);

	app.wayBack.pressMouseBack();

	await expect.poll(() => app.fileHistory.shownPath()).toBe(FILE);
	expect(app.fileHistory.listed()).toBe(false);
});
