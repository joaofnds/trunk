import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

describe("a try at connecting that has had its time", () => {
	afterEach(teardown);

	it("leaves no connection of its own waiting", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");

		await app.machines.loseDeltaToSilence();

		expect(app.machines.connectionsNeverAnswered()).toHaveLength(1);
		expect(app.machines.connectionsLeftWaiting()).toEqual([]);
	});
});
