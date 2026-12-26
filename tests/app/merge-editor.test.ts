import { afterEach, describe, expect, it } from "vitest";
import { git } from "./harness/git.js";

import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { INCOMING, openConflict } from "./histories/conflicted-rebase.js";

describe("the merge editor", () => {
	afterEach(teardown);

	it("keeps picked Output available when another process aborts the rebase", async () => {
		const app = await openConflict();
		await app.mergeEditor.takeAllIncoming();

		await app.events.rebaseAbortedElsewhere(app.repo.path);

		const previous = await app.elapseUntil("the picked Output to recover", () =>
			app.mergeEditor.recoveredOutput(),
		);
		expect(previous).toBe(INCOMING);
	});

	it("can reopen a closed draft after another process stages its file", async () => {
		const app = await openConflict();
		await app.mergeEditor.typeOutput("my resolution");
		await app.mergeEditor.close();
		git(app.repo.path, ["add", "g.txt"]);
		await app.events.externalChange(app.repo.path, [".git/index"]);
		await app.elapseUntil("g.txt to move to staged", () =>
			app.staging.stagedFiles().some((file) => file.includes("g.txt"))
				? true
				: null,
		);
		expect(app.mergeEditor.isShowing()).toBe(false);

		await app.mergeEditor.recover("g.txt");

		await expect
			.poll(() => app.mergeEditor.recoveredOutput())
			.toBe("my resolution");
	});

	it("copies the conflict path and keeps wrapping enabled in the staged diff", async () => {
		const app = await openConflict();
		await app.mergeEditor.fileContextMenu("g.txt");
		app.contextMenu.choose("Copy Absolute Path");
		expect(app.clipboard.text).toBe(`${app.repo.path}/g.txt`);
		await app.mergeEditor.toggleWordWrap();
		await expect.poll(() => app.mergeEditor.wrapsOutput()).toBe(true);
		await app.mergeEditor.takeAllIncoming();
		await app.mergeEditor.saveAndResolve();
		await app.staging.openStagedFile("g.txt");
		await expect.poll(() => app.diffPane.wrapsLine(INCOMING)).toBe(true);
	});

	it("resolves a file with the side chosen in its menu", async () => {
		const app = await openConflict();
		await app.staging.conflictedFileContextMenu("g.txt");
		app.contextMenu.choose("Take All Incoming");

		await waitFor("g.txt in the resolved section", () =>
			app.staging.stagedFiles().some((file) => file.includes("g.txt"))
				? true
				: null,
		);
		expect(git(app.repo.path, ["show", ":g.txt"])).toBe(INCOMING);
	});

	it("saves the taken side into the file and marks it resolved", async () => {
		const app = await openConflict();
		await app.mergeEditor.takeAllIncoming();
		await app.mergeEditor.saveAndResolve();

		await waitFor("g.txt in the resolved section", () =>
			app.staging.stagedFiles().some((file) => file.includes("g.txt"))
				? true
				: null,
		);
		expect(app.repo.workingTreeFile("g.txt")).toBe(INCOMING);
		expect(git(app.repo.path, ["show", ":g.txt"])).toBe(INCOMING);
	});
});
