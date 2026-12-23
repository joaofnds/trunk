import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
	],
};

describe("a status refresh still under way when its machine is lost", () => {
	afterEach(teardown);

	it("says nothing beside what the tab says of the machine", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		const refresh = app.holdCommand("get_operation_state");
		await app.openOnDelta("First");
		await app.machines.loseDelta();

		refresh();
		await app.settled();

		expect(app.toasts()).toEqual([]);
	});
});
