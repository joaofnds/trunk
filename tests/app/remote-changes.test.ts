import { afterEach, describe, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	showingItsWorkingTreeOnDelta,
	showsBothFiles,
} from "./histories/edit-on-delta.js";

describe("a change in a repository on another machine", () => {
	afterEach(teardown);

	it("shows a file written there from outside the application", async () => {
		const app = await showingItsWorkingTreeOnDelta();

		app.repo.writeWorkingTreeFile("new.txt", "new\n");

		await app.elapseUntil("the file written on delta", () =>
			showsBothFiles(app),
		);
		expect(app.staging.unstagedFiles()).toEqual(["M a.txt", "A new.txt"]);
	});

	it("shows one written after its server was replaced", async () => {
		const app = await showingItsWorkingTreeOnDelta();
		await app.settled();
		await app.machines.endServers();
		await app.staging.openFile("a.txt");
		await waitFor(
			"the diff the new server answers with",
			() => app.staging.addedLines().length > 0,
		);

		app.repo.writeWorkingTreeFile("new.txt", "new\n");

		await app.elapseUntil("the file written on delta", () =>
			showsBothFiles(app),
		);
		expect(app.staging.unstagedFiles()).toEqual(["M a.txt", "A new.txt"]);
		expect(app.machines.servers()).toHaveLength(2);
	});
});
