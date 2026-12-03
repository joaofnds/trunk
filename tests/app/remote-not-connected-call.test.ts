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

describe("a commit selected while its machine is not connected", () => {
	afterEach(teardown);

	it("is taken back, with why left to what the tab says of the machine", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.loseDelta();

		await app.pressCommitUntilTakenBack("First");

		expect(app.toasts()).toEqual([]);
		expect(app.notConnected()?.says).toBe(
			"Not connected to delta. Reconnecting…",
		);
	});
});
