import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a" },
		{ step: "commit", message: "First" },
	],
};

describe("a machine reached from a tagged device", () => {
	afterEach(teardown);

	it("opens nothing there, and the tab says the machine is not its own", async () => {
		const app = await setup({
			repo: ONE_COMMIT,
			otherMachines: true,
			reachedAs: "a tagged device",
		});

		await app.openByName(`tailnet://delta${app.repo.path}`);

		await expect(
			app.elapseUntil("the open to fail", () => app.failedOpen()),
		).resolves.toBe(
			"Could not connect to delta: this machine is tagged in Tailscale, so no machine is its own",
		);
		expect(app.serversOnOtherMachines()).toEqual([]);
	});
});
