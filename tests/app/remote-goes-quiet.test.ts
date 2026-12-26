import { afterEach, describe, it } from "vitest";
import { LONGEST_WAIT_MS } from "../../src/lib/machines/reconnect-wait.js";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

describe("a machine whose link goes quiet without closing, as a closed lid leaves it", () => {
	afterEach(teardown);

	it("is said to be not connected, and is connected again with no gesture once it answers", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		app.machines.deltaGoesQuiet();

		await app.machines.linkSilenceRunsOut();
		await app.machines.connectingTakesTooLong();
		await app.connectionBand.saysWhyNotConnected();
		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil("the tab to say nothing of delta", () =>
			app.connectionBand.notConnected() === null ? true : null,
		);
	});
});
