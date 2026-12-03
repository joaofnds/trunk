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

describe("a try at connecting again that goes on for longer than goes unsaid", () => {
	afterEach(teardown);

	it("has the tab say the machine is not connected, and a commit pressed then refused at once", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.deltaGoesSilent();

		await app.connectingOutlastsItsGrace();
		const said = await app.elapseUntil("what the tab says of delta", () =>
			app.notConnected(),
		);
		await app.repo.pressCommit("First");

		expect(said).toEqual({
			says: "Not connected to delta. Reconnecting…",
			reason: null,
			offers: ["Retry"],
		});
		await expect(
			app.elapseUntil("what the press is answered with", () =>
				app.toasts().length > 0 ? app.toasts() : null,
			),
		).resolves.toEqual(["Not connected to delta."]);
		expect(app.connectionsLeftWaiting()).toHaveLength(1);
	});
});
