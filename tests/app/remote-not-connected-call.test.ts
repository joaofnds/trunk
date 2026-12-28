import { afterEach, describe, expect, it } from "vitest";
import { LONGEST_WAIT_MS } from "../../src/lib/machines/reconnect-wait.js";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/two-commits.js";

describe("a commit pressed while its machine is not connected", () => {
	afterEach(teardown);

	it("stays selected, with the details pane saying it opens once the machine answers", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.loseDelta();

		await app.repo.pressCommit("First");

		await app.elapseUntil("the details pane to wait for delta", () =>
			app.commitDetail.waitsFor("delta"),
		);
		expect(app.commitDetail.pendingSays()).toBe(
			`Commit ${app.repo.shaOf("First")} opens once delta is connected.`,
		);
		expect(app.repo.showsAsSelected("First")).toBe(true);
		expect(app.toasts()).toEqual([]);
	});

	it("opens once the machine answers again", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.loseDelta();
		await app.repo.pressCommit("First");
		await app.elapseUntil("the details pane to wait for delta", () =>
			app.commitDetail.waitsFor("delta"),
		);

		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil(
			"the details of First",
			() => app.commitDetail.summary() === "First",
		);
	});
});
