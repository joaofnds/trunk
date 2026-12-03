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

describe("a try given up at a machine whose ssh a wrapper started", () => {
	afterEach(teardown);

	it("leaves no connection of its own waiting", async () => {
		const app = await setup({
			repo: TWO_COMMITS,
			otherMachines: true,
			sshIsWrapped: true,
		});
		await app.openOnDelta("Second");
		await app.settled();
		await app.deltaNeverConnects();

		await app.connectingTakesTooLong();

		expect(app.connectionsNeverAnswered()).toHaveLength(1);
		expect(await app.leftRunningOnOtherMachines()).toEqual([]);
	});
});
