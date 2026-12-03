import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a" },
		{ step: "commit", message: "First" },
	],
};

describe("a machine reached from a device signed in with another login", () => {
	afterEach(teardown);

	it("opens nothing there, and the tab says the machine is not its own", async () => {
		const app = await setup({
			repo: ONE_COMMIT,
			otherMachines: true,
			reachedAs: "another login",
		});

		await app.openByName(`tailnet://delta${app.repo.path}`);

		await expect(
			app.elapseUntil("the open to fail", () => app.failedOpen()),
		).resolves.toBe(
			"Could not connect to delta: it is not signed in to Tailscale with this machine's login",
		);
		expect(app.serversOnOtherMachines()).toEqual([]);
	});
});
