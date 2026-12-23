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

describe("a server that ends while its machine still answers", () => {
	afterEach(teardown);

	it("is replaced with no gesture and no word of the connection", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.settled();

		await app.machines.endServers();
		app.repo.writeWorkingTreeFile("meanwhile.txt", "written meanwhile\n");

		await app.elapseUntil("the file written meanwhile", () =>
			app.repo.showsWorkingTreeRow() ? true : null,
		);
		expect(app.connectionBand.notConnected()).toBeNull();
		expect(app.triesAtReconnecting()).toBe(0);
	});
});
