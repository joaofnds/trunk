import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** A commit, then an edit no commit holds, so the working tree has a row to open. */
const ONE_EDIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "b\n" },
	],
};

/** The application with that repository on delta open on its working tree. */
async function showingItsWorkingTreeOnDelta(): Promise<AppDriver> {
	const app = await setup({ repo: ONE_EDIT, otherMachines: true });
	await app.openByName(`ssh://delta${app.repo.path}`);
	await app.staging.open();
	await app.elapseUntil("the edit on delta", () =>
		app.staging.unstagedFiles().length > 0 ? true : null,
	);

	return app;
}

function showsBothFiles(app: AppDriver): string[] | null {
	const files = app.staging.unstagedFiles();

	return files.length > 1 ? files : null;
}

describe("a change in a repository on another machine", () => {
	afterEach(teardown);

	it("shows a file written there from outside the application", async () => {
		const app = await showingItsWorkingTreeOnDelta();

		app.repo.writeWorkingTreeFile("new.txt", "new\n");

		await expect(
			app.elapseUntil("the file written on delta", () => showsBothFiles(app)),
		).resolves.toEqual(["M a.txt", "A new.txt"]);
	});

	it("shows one written after its server was replaced", async () => {
		const app = await showingItsWorkingTreeOnDelta();
		await app.settled();
		await app.endServersOnOtherMachines();
		await app.staging.openFile("a.txt");
		await waitFor("the diff the new server answers with", () =>
			app.staging.addedLines().length > 0 ? true : null,
		);

		app.repo.writeWorkingTreeFile("new.txt", "new\n");

		await expect(
			app.elapseUntil("the file written on delta", () => showsBothFiles(app)),
		).resolves.toEqual(["M a.txt", "A new.txt"]);
		expect(app.serversOnOtherMachines()).toHaveLength(2);
	});
});
