import { afterEach, describe, it } from "vitest";
import { LONGEST_WAIT_MS } from "../../src/lib/machines/reconnect-wait.js";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

describe("a machine that answers again after tries it never answered", () => {
	afterEach(teardown);

	it("is connected with no gesture, and its tab shows what was written there meanwhile", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.loseDeltaToSilence();
		app.advanceBy(LONGEST_WAIT_MS);
		await app.machines.connectingTakesTooLong();
		app.repo.writeWorkingTreeFile("meanwhile.txt", "written while away\n");

		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil("the file written meanwhile", () =>
			app.repo.showsWorkingTreeRow() ? true : null,
		);
		await app.elapseUntil("the tab to say nothing of delta", () =>
			app.connectionBand.notConnected() === null ? true : null,
		);
	});
});
