import { afterEach, describe, expect, it } from "vitest";
import { ONE_COMMIT } from "./drivers/one-commit.js";
import { setup, teardown } from "./harness/index.js";

describe("a repository on a machine that never answers", () => {
	afterEach(teardown);

	it("fails the open, saying the machine did not answer in time", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		await app.machines.goesSilent("gamma");
		await app.openByName(`tailnet://gamma${app.repo.path}`);

		await app.machines.connectingTakesTooLong();

		await expect(
			app.elapseUntil("the open to fail", () => app.failedOpen()),
		).resolves.toBe("Could not connect to gamma: it did not answer in time");
		expect(app.machines.connectionsNeverAnswered()).toHaveLength(1);
	});
});
