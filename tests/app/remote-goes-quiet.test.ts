import { afterEach, describe, it } from "vitest";
import { LONGEST_WAIT_MS } from "../../src/lib/machines/machine-connections.svelte.js";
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

describe("a machine whose link goes quiet without closing, as a closed lid leaves it", () => {
	afterEach(teardown);

	it("is said to be not connected, and is connected again with no gesture once it answers", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		app.machines.deltaGoesQuiet();

		await app.machines.linkSilenceRunsOut();
		await app.machines.connectingTakesTooLong();
		await app.connectionBand.saysWhyNotConnected();
		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil("the tab to say nothing of delta", () =>
			app.connectionBand.notConnected() === null ? true : null,
		);
	});
});
