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

describe("Retry after a try the machine never answered", () => {
	afterEach(teardown);

	it("tries the machine at once", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.loseDeltaToSilence();
		const triesBeforeTheFirst = app.triesAtReconnecting();
		await app.connectionBand.retry();
		expect(app.triesAtReconnecting()).toBe(triesBeforeTheFirst + 1);
		await app.machines.connectingTakesTooLong();
		app.machines.deltaAnswersAgain();
		const triesBefore = app.triesAtReconnecting();

		await app.connectionBand.retry();

		expect(app.triesAtReconnecting()).toBe(triesBefore + 1);
		await app.elapseUntil("the tab to say nothing of delta", () =>
			app.connectionBand.notConnected() === null ? true : null,
		);
	});
});
