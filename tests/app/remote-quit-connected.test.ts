import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

describe("the application quitting with a repository open on another machine", () => {
	afterEach(teardown);

	it("leaves no server of its own running there", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.settled();

		await app.quit();

		expect(app.machines.servers()).toHaveLength(1);
		expect(await app.machines.leftRunning()).toEqual([]);
	});
});
