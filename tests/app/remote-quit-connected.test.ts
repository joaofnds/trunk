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

describe("the application quitting with a repository open on another machine", () => {
	afterEach(teardown);

	it("leaves no server of its own running there", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.settled();

		await app.quit();

		expect(app.serversOnOtherMachines()).toHaveLength(1);
		expect(await app.leftRunningOnOtherMachines()).toEqual([]);
	});
});
