import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import { git } from "./harness/git.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const TO_STAGE: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: "alpha\n" },
		{ step: "commit", message: "write the notes" },
		{ step: "file", path: "notes.txt", content: "staged above\nalpha\n" },
	],
};

describe("a commit made while a diff stays open over the graph", () => {
	let app: AppDriver;

	beforeEach(async () => {
		app = await setup({ repo: TO_STAGE });
		await app.repo.open();
		await app.staging.open();
		await app.staging.stageFile("notes.txt");
		writeFileSync(
			join(app.repo.path, "notes.txt"),
			"staged above\nalpha\nunstaged below\n",
		);
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await app.staging.openFile("notes.txt");
	});

	afterEach(teardown);

	it("has the lines it took credited to who committed them", async () => {
		await app.fileHistory.creditOf("staged above");
		const beforeCommit = app.fileHistory.drawnCredits();

		await app.staging.commit("add a line above");
		const committed = await waitFor("the credit of the commit", () => {
			const [credit] = app.fileHistory.drawnCredits();
			return credit && credit !== "Staged" ? credit : null;
		});

		expect(beforeCommit).toEqual(["Staged"]);
		expect(committed).toMatch(/^Test User, /);
	});

	it("is what Undo takes back", async () => {
		await app.staging.commit("add a line above");
		await waitFor("the commit in the graph the diff covers", () =>
			app.repo.commitRows().includes("add a line above") ? true : null,
		);
		await waitFor("the staged list to empty", () =>
			app.staging.stagedFiles().length === 0 ? true : null,
		);

		await app.toolbar.undo();
		await waitFor("the staged file to return", () =>
			app.staging.stagedFiles().length === 1 ? true : null,
		);
		const subjects = git(app.repo.path, ["log", "--format=%s"]);

		expect(subjects.trim()).toBe("write the notes");
	});
});
