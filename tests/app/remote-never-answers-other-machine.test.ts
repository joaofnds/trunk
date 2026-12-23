import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "b.txt", content: "b\n" },
		{ step: "commit", message: "Second" },
	],
};

describe("a try at a machine that never answers", () => {
	afterEach(teardown);

	it("holds up no repository on another machine", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.settled();
		await app.machines.deltaGoesSilent();
		await app.machines.connectionWaits();
		app.repo.writeWorkingTreeFile("meanwhile.txt", "written meanwhile\n");
		await app.newTab();

		await app.openByName(`tailnet://gamma${app.repo.path}`);

		await app.elapseUntil("the change the repository on gamma has", () =>
			app.repo.showsWorkingTreeRow() ? true : null,
		);
		expect(app.machines.connectionsLeftWaiting()).toHaveLength(1);
	});
});
