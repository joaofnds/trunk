import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { diffText } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const FILE = "src/sample.ts";
const FIRST = "const first = 1;";
const LAST = "const last = 9;";
const before = `${FIRST}\nconst second = 2;\nconst previous = 3;\nconst fourth = 4;\n${LAST}\n`;
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: before },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: before.replace("previous", "current"),
		},
	],
};

const LONG: RepoSpec = {
	steps: [
		{
			step: "file",
			path: FILE,
			content: Array.from(
				{ length: 300 },
				(_, i) => `const line${i} = ${i};\n`,
			).join(""),
		},
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "const only = 1;\n" },
	],
};

const WIDE: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "under();\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: `wide(${"0123456789".repeat(40)});\nunder();\n`,
		},
	],
};
const ADDED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "one();\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: "one();\ntwo();\nthree();\nfour();\n",
		},
	],
};

describe("the author's name of the line pointed at", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for([
		{ view: "inline", side: "" },
		{ view: "file", side: "" },
		{ view: "split", side: "old" },
		{ view: "split", side: "new" },
	] as const)(
		"sits inside that line in a $view diff $side",
		async ({ view, side }, context) => {
			const holding = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.pointedLine.pointAt(FIRST, side);
					await diff.pointedLine.pointAt(LAST, side);
					return diff.pointedLine.lineHoldingAuthor();
				},
			);

			expect(holding).toEqual({ line: LAST, side });
		},
	);

	test("stays inside its line while the code scrolls", async (context) => {
		const holding = await harness.open(
			context,
			diffText(LONG, FILE, "inline"),
			async (diff) => {
				await diff.pointedLine.pointAt("const line9 = 9;");
				await diff.pointedLine.wheel(90);
				return diff.pointedLine.lineHoldingAuthor();
			},
		);

		expect(holding).toEqual({ line: "const line9 = 9;", side: "" });
	});

	test("stays inside its line when the code above it wraps", async (context) => {
		const holding = await harness.open(
			context,
			diffText(WIDE, FILE, "inline"),
			async (diff) => {
				await diff.pointedLine.pointAt("under();");
				await diff.pointedLine.leaveSideways("under();");
				await diff.wrap();
				return diff.pointedLine.lineHoldingAuthor();
			},
		);

		expect(holding).toEqual({ line: "under();", side: "" });
	});

	test.for(["inline", "split", "file"] as const)(
		"moves from line to line of a %s diff on one layer",
		async (view, context) => {
			const oneLayer = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.pointedLine.namesFromOneLayer(FIRST, LAST),
			);

			expect(oneLayer).toBe(true);
		},
	);

	test.for([
		{ view: "inline", side: "" },
		{ view: "file", side: "" },
		{ view: "split", side: "old" },
		{ view: "split", side: "new" },
	] as const)(
		"lets a drag over it select that line's text alone in a $view diff $side",
		async ({ view, side }, context) => {
			const selected = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.pointedLine.dragOntoAuthor(FIRST, side),
			);

			expect(selected.trimEnd()).toBe(FIRST);
		},
	);

	test.for(["inline", "file"] as const)(
		"lets lines dragged in a %s diff be taken back past it",
		async (view, context) => {
			const action = await harness.open(
				context,
				diffText(ADDED, FILE, view),
				async (diff) => {
					await diff.pointedLine.dragLinesBackOntoAuthor("two();", "four();");
					return diff.comments.actions();
				},
			);

			expect(action.map((name) => name.trim())).toEqual(["Comment on 1 Line"]);
		},
	);
});

describe("the line the pointer leaves the code from", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for(["inline", "split", "file"] as const)(
		"keeps the author's name on the last line of a %s diff after a flick to the space below",
		async (view, context) => {
			const line = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.pointedLine.flickOut(FIRST, "below"),
			);

			expect(line).toBe(LAST);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"keeps the author's name on the first line of a %s diff after a flick out of the pane above",
		async (view, context) => {
			const line = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.pointedLine.flickOut(LAST, "above"),
			);

			expect(line).toBe(FIRST);
		},
	);
});
