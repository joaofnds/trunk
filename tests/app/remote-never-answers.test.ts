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

describe("a repository on a machine that goes silent", () => {
	afterEach(teardown);

	it("says it is not connected once a try at connecting has had its time", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.deltaGoesSilent();

		await app.connectingTakesTooLong();

		await expect(
			app.elapseUntil("what the tab says of delta", () => app.notConnected()),
		).resolves.toEqual({
			says: "Not connected to delta. Reconnecting…",
			reason: "it did not answer in time",
			offers: ["Retry"],
		});
		expect(app.repo.commitRows()).toEqual(["Second", "First"]);
	});
});
