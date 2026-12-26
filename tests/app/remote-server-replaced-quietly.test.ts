import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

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
