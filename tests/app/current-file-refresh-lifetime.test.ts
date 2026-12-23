import { afterEach, describe, expect, it } from "vitest";
import { keepChanging } from "./drivers/change-stream.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const WATCHED = "src/watched.ts";
const EDITED = "src/edited.ts";
const SETTLED = "const answer = 44;\nexport { answer };\n";

const ONE_TRACKED_FILE: RepoSpec = {
	steps: [
		{
			step: "file",
			path: WATCHED,
			content: "const answer = 42;\nexport { answer };\n",
		},
		{ step: "file", path: EDITED, content: "let count = 0;\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: EDITED, content: "let count = 1;\n" },
	],
};

describe("a current-file read still in flight when more changes arrive", () => {
	afterEach(teardown);

	it("admits one read and one catch-up however many events arrive", async () => {
		const app = await setup({ repo: ONE_TRACKED_FILE });
		await app.repo.open();
		await app.review.openPanel();
		await app.openTrackedFile("watched");
		const before = app.count("open_current_file");
		const release = app.holdCommand("open_current_file");

		await keepChanging(app, 8);
		const whileUnanswered = app.count("open_current_file");
		app.repo.writeWorkingTreeFile(WATCHED, SETTLED);
		release();
		await app.settled();

		expect(whileUnanswered).toBe(before + 1);
		expect(app.count("open_current_file")).toBe(before + 2);
		expect(app.diffPane.contextLines()).toEqual([
			"const answer = 44;",
			"export { answer };",
		]);
	});

	it("leaves the surface the user picked instead while it was in flight", async () => {
		const app = await setup({ repo: ONE_TRACKED_FILE });
		await app.repo.open();
		await app.staging.open();
		await app.review.openPanel();
		await app.openTrackedFile("watched");
		const refresh = app.holdNextCommand("open_current_file");
		app.repo.writeWorkingTreeFile(WATCHED, SETTLED);
		await app.events.externalChange(app.repo.path);
		await refresh.entered();

		await app.staging.openFile(EDITED);
		await waitFor("the staging diff", () =>
			app.staging.addedLines().length > 0 ? true : null,
		);
		refresh.release();
		await app.settled();

		expect(app.diffPane.selectedPath()).toBe(EDITED);
		expect(app.staging.addedLines()).toEqual(["let count = 1;"]);
	});

	it("does not bring the pane back once the user has closed it", async () => {
		const app = await setup({ repo: ONE_TRACKED_FILE });
		await app.repo.open();
		await app.review.openPanel();
		await app.openTrackedFile("watched");
		const refresh = app.holdNextCommand("open_current_file");
		app.repo.writeWorkingTreeFile(WATCHED, SETTLED);
		await app.events.externalChange(app.repo.path);
		await refresh.entered();

		await app.diffPane.close();
		refresh.release();
		await app.settled();

		expect(app.diffPane.selectedPath()).toBeNull();
		expect(app.diffPane.contextLines()).toEqual([]);
	});
});
