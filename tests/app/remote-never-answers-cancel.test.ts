import { afterEach, describe, expect, it } from "vitest";
import { ONE_COMMIT } from "./drivers/one-commit.js";
import { setup, teardown } from "./harness/index.js";

describe("an open cancelled while its machine never answers", () => {
	afterEach(teardown);

	it("stops waiting at once and says nothing when the try fails later", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		await app.machines.goesSilent("gamma");
		await app.openByName(`tailnet://gamma${app.repo.path}`);
		await app.machines.connectionWaits();

		await app.cancelOpen("Connecting to gamma…");
		await app.machines.connectingTakesTooLong();

		expect(app.opening()).toBeNull();
		expect(app.failedOpen()).toBeNull();
	});
});
