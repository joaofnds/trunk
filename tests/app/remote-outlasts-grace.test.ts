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

	it("has the tab say the machine is not connected, and a commit pressed then wait for it at once", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.deltaGoesSilent();

		await app.machines.connectingOutlastsItsGrace();
		const said = await app.elapseUntil("what the tab says of delta", () =>
			app.connectionBand.notConnected(),
		);
		await app.repo.pressCommit("First");
		const pending = await app.elapseUntil(
			"the details pane to wait for delta",
			() =>
				app.commitDetail.pendingSays()?.includes("delta")
					? app.commitDetail.pendingSays()
					: null,
		);

		expect(said).toEqual({
			says: "Not connected to delta.",
			reason: null,
			next: "Trunk tries again by itself.",
			offers: ["Retry"],
		});
		expect(pending).toBe(
			`Commit ${app.repo.shaOf("First")} opens once delta answers.`,
		);
		expect(app.toasts()).toEqual([]);
		expect(app.machines.connectionsLeftWaiting()).toHaveLength(1);
	});
});
