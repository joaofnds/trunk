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

describe("a repository on a machine that stops answering", () => {
	afterEach(teardown);

	it("says it is not connected, with why, over the commits it had", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");

		await app.machines.deltaStopsAnswering();

		await expect(
			app.elapseUntil("what the tab says of delta", () =>
				app.connectionBand.notConnected(),
			),
		).resolves.toEqual({
			says: "Not connected to delta.",
			reason: "It could not be reached.",
			next: "Trunk tries again by itself.",
			offers: ["Retry"],
		});
		expect(app.repo.commitRows()).toEqual(["Second", "First"]);
	});
});
