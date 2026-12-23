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

describe("a try at connecting that has had its time", () => {
	afterEach(teardown);

	it("leaves no connection of its own waiting", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");

		await app.machines.loseDeltaToSilence();
		await app.machines.connectionsStopWaiting();

		expect(app.machines.connectionsNeverAnswered()).toHaveLength(1);
		expect(app.machines.connectionsLeftWaiting()).toEqual([]);
	});
});
