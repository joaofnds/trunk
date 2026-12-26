import { afterEach, describe, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { openThreeAddedLines } from "./histories/three-added-lines.js";

describe("a drag down a diff's gutter", () => {
	afterEach(teardown);

	it("selects every line the pointer crosses with the button held", async () => {
		const app = await openThreeAddedLines();

		await app.staging.dragLines("extra a", "extra b", "extra c");

		const offered = await waitFor("line actions on the selection", () =>
			app.staging.lineActions().length > 0 ? app.staging.lineActions() : null,
		);
		expect(offered).toEqual(["Discard Lines (3)", "Stage Lines (3)"]);
	});

	it("selects nothing more once the pointer moves with no button held", async () => {
		const app = await openThreeAddedLines();
		await app.staging.dragLines("extra a");

		app.staging.hoverLine("extra c");

		await app.settled();
		expect(app.staging.lineActions()).toEqual([
			"Discard Lines (1)",
			"Stage Lines (1)",
		]);
	});
});
