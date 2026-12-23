import { afterEach, describe, expect, it } from "vitest";
import { LONGEST_WAIT_MS } from "../../src/lib/machines/machine-connections.svelte.js";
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

describe("a commit pressed while its machine is not connected", () => {
	afterEach(teardown);

	it("stays selected, with the details pane saying it opens once the machine answers", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.machines.loseDelta();

		await app.repo.pressCommit("First");

		const says = await app.elapseUntil(
			"the details pane to wait for delta",
			() =>
				app.repo.pendingCommitSays()?.includes("delta")
					? app.repo.pendingCommitSays()
					: null,
		);
		expect(says).toBe(
			`Commit ${app.repo.shaOf("First")} opens once delta answers.`,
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
			app.repo.pendingCommitSays()?.includes("delta") ? true : null,
		);

		app.machines.deltaAnswersAgain();
		app.advanceBy(LONGEST_WAIT_MS);

		await app.elapseUntil("the details of First", () =>
			app.repo.selectedCommitSummary() === "First" ? true : null,
		);
	});
});
