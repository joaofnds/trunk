import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { diffText } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { CROSSES_TEN, EDITED, FILE, NUMBERED } from "./sample-diffs.js";

describe("diff text layout", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for(["inline", "split", "file"] as const)(
		"draws %s code in the app's monospace font",
		async (view, context) => {
			const { drawn, token } = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.layout.codeFamilies(),
			);

			expect(drawn).toEqual([token]);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"starts every %s line's code at one x across one- and two-digit line numbers",
		async (view, context) => {
			const starts = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
				(diff) => diff.layout.codeStarts(),
			);

			const xPerLane = Object.values(starts).map((lefts) => lefts.length);
			expect(new Set(xPerLane)).toEqual(new Set([1]));
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"puts the caret of a %s press beyond a line's text at that line's end",
		async (view, context) => {
			const anchor = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
				async (diff) => {
					await diff.selection.pressBeyondEnd("    });", 40);
					const anchor = await diff.selection.anchor();
					await diff.selection.release();

					return anchor;
				},
			);

			expect(anchor).toEqual({ line: "    });", column: 7 });
		},
	);

	test.for([
		{
			view: "inline",
			copied:
				"    let app: App;\n\n    let other: App;\n    beforeEach(() => {\n        app = new App();\n    });",
		},
		{
			view: "split",
			copied:
				"    let app: App;\n\n    beforeEach(() => {\n        app = new App();\n    });",
		},
		{
			view: "file",
			copied:
				"    let app: App;\n    let other: App;\n    beforeEach(() => {\n        app = new App();\n    });",
		},
	] as const)(
		"copies the source lines a $view drag covers, on the side it starts",
		async ({ view, copied }, context) => {
			const text = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
				async (diff) => {
					await diff.selection.dragFromEndTo("    });", "    let app: App;");
					return diff.selection.copy();
				},
			);

			expect(text).toBe(copied);
		},
	);
});
