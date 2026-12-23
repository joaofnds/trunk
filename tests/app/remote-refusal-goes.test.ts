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

describe("a refusal for a machine that was not connected", () => {
	afterEach(teardown);

	it("goes once the machine is connected again", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.repo.selectCommit("Second");
		await app.settled();
		await app.machines.loseDelta();
		await app.repo.pressToCompareWith("First");
		await app.elapseUntil("the refusal", () =>
			app.toasts().length > 0 ? true : null,
		);

		app.machines.deltaAnswersAgain();
		await app.connectionBand.retry();
		await app.elapseUntil("the tab to say nothing of delta", () =>
			app.connectionBand.notConnected() === null ? true : null,
		);

		expect(app.toasts()).toEqual([]);
	});
});
