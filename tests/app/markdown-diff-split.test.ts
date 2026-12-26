import { afterEach, describe, expect, it } from "vitest";
import { showRenderedDoc } from "./drivers/rendered-doc.js";
import { setup, teardown } from "./harness/index.js";
import { waitForSome } from "./harness/wait.js";
import { EDITED_LONG_LIST, editedDoc } from "./histories/edited-doc.js";

const EDITED_PARAGRAPH = editedDoc({
	before: "State a finding as fact. Put no headline in front of it.",
	after: "State a finding as fact. Put no preamble in front of it.",
});

describe("the rendered markdown diff, side by side", () => {
	afterEach(teardown);

	it("marks the changed words in each column and washes neither", async () => {
		const app = await setup({ repo: EDITED_PARAGRAPH });
		await showRenderedDoc(app);
		await app.diffPane.showSideBySide();

		const before = await waitForSome("the before column's mark", () =>
			app.diffPane.renderedColumnMarks("before"),
		);

		expect(before).toEqual(["headline"]);
		expect(app.diffPane.renderedColumnMarks("after")).toEqual(["preamble"]);
		expect(
			app.diffPane.renderedWashed(),
			"the prose reads on the pane background, not through a wash",
		).toHaveLength(0);
	});

	it("shows a fold note in both columns, one per gap", async () => {
		const app = await setup({ repo: EDITED_LONG_LIST });
		await showRenderedDoc(app);
		await app.diffPane.showSideBySide();

		const notes = await waitForSome("the split fold notes", () =>
			app.diffPane.renderedFoldNotes(),
		);
		expect(notes).toEqual([
			"7 items hidden",
			"6 items hidden",
			"7 items hidden",
			"6 items hidden",
		]);
	});

	it("tints a changed item as a child of the block's outermost list", async () => {
		const doc = (third: string) =>
			["- alpha", "- beta", `- ${third}`].join("\n");
		const app = await setup({
			repo: editedDoc({ before: doc("old"), after: doc("new") }),
		});
		await showRenderedDoc(app);
		await app.diffPane.showSideBySide();

		const tinted = await waitForSome("the tinted items", () =>
			app.diffPane.renderedTintedItems(),
		);

		expect(tinted).toEqual([
			{ text: "old", outermost: true },
			{ text: "new", outermost: true },
		]);
	});
});
