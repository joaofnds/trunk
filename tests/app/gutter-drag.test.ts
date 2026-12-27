import { afterEach, describe, expect, it } from "vitest";

import { teardown } from "./harness/index.js";
import { waitForSome } from "./harness/wait.js";
import { openThreeAddedLines } from "./histories/three-added-lines.js";

describe("a drag down a diff's gutter", () => {
	afterEach(teardown);

	it("selects every line the pointer crosses with the button held", async () => {
		const app = await openThreeAddedLines();

		await app.staging.dragLines("extra a", "extra b", "extra c");

		const offered = await waitForSome("line actions on the selection", () =>
			app.staging.lineActions(),
		);
		expect(offered).toEqual(["Discard lines (3)", "Stage lines (3)"]);
	});

	it("selects nothing more once the pointer moves with no button held", async () => {
		const app = await openThreeAddedLines();
		await app.staging.dragLines("extra a");

		app.staging.hoverLine("extra c");

		await app.settled();
		expect(app.staging.lineActions()).toEqual([
			"Discard lines (1)",
			"Stage lines (1)",
		]);
	});
});
