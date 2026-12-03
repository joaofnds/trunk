import { afterEach, describe, expect, it } from "vitest";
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

describe("a commit selected while its machine is not connected", () => {
	afterEach(teardown);

	it("is refused in the words the tab says of the machine", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Second");
		await app.loseDelta();

		await app.repo.pressCommit("First");

		await expect(
			app.elapseUntil("what the press is answered with", () =>
				app.toasts().length > 0 ? app.toasts() : null,
			),
		).resolves.toEqual(["Not connected to delta."]);
	});
});
