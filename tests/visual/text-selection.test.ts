import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const FILE = "src/sample.ts";
const before = "const start = 1;\nconst previous = 2;\n\nconst finish = 3;\n";
const after = before.replace("previous", "current");
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: before },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: after },
	],
};

describe("diff text selection", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for([
		{
			view: { layout: "inline" as const },
			lines: [
				"nst start = 1;",
				"const previous = 2;",
				"const current = 2;",
				"",
			],
			underlinedWords: ["previous", "current"],
		},
		{
			view: { layout: "split" as const, crossColumns: true },
			lines: ["nst start = 1;", "const current = 2;", ""],
			underlinedWords: ["current"],
		},
	])(
		"draws an unbroken $view.layout selection without end marks",
		async ({ view, lines, underlinedWords }, context) => {
			const selection = await harness.dragDiffText(
				EDITED,
				FILE,
				view,
				["const start", "const finish"],
				context,
			);

			expect(selection).toEqual({
				copied: `${lines.join("\n")}\n`,
				visible: true,
				fills: lines.map(() => 1),
				endMarks: false,
				underlinedWords,
				gaps: lines.slice(1).map(() => 0),
			});
		},
	);

	test("keeps the highlight continuous through word wrap", async (context) => {
		const longLine = `const current = "${"word ".repeat(48)}";`;
		const repo: RepoSpec = {
			steps: [
				{ step: "file", path: FILE, content: before },
				{ step: "commit", message: "base" },
				{
					step: "file",
					path: FILE,
					content: after.replace("const current = 2;", longLine),
				},
			],
		};

		const selection = await harness.dragDiffText(
			repo,
			FILE,
			{ layout: "inline", wrap: true },
			["const start", "const finish"],
			context,
		);

		expect(selection.visible).toBe(true);
		expect(selection.fills.length).toBeGreaterThan(4);
		expect(selection.fills.every((fill) => fill === 1)).toBe(true);
		expect(selection.gaps.every((gap) => gap === 0)).toBe(true);
		expect(selection.copied).toBe(
			`nst start = 1;\nconst previous = 2;\n${longLine}\n\n`,
		);
	});
});

const NUMBERED = "src/numbered.ts";
const numbered = (middle: string) =>
	[
		"const one = 1;",
		"const two = 2;",
		"const three = 3;",
		"const four = 4;",
		"const five = 5;",
		"describe(Sweep, () => {",
		"    let app: App;",
		middle,
		"    beforeEach(() => {",
		"        app = new App();",
		"    });",
		"});",
		"",
	].join("\n");
const CROSSES_TEN: RepoSpec = {
	steps: [
		{ step: "file", path: NUMBERED, content: numbered("") },
		{ step: "commit", message: "base" },
		{ step: "file", path: NUMBERED, content: numbered("    let other: App;") },
	],
};

describe("diff text layout", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for(["inline", "split", "file"] as const)(
		"starts every %s line's code at one x across one- and two-digit line numbers",
		async (view, context) => {
			const starts = await harness.readDiffText(
				CROSSES_TEN,
				NUMBERED,
				view,
				context,
				(diff) => diff.codeStarts(),
			);

			for (const lefts of Object.values(starts)) expect(lefts).toHaveLength(1);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"puts the caret of a %s press beyond a line's text at that line's end",
		async (view, context) => {
			const anchor = await harness.readDiffText(
				CROSSES_TEN,
				NUMBERED,
				view,
				context,
				async (diff) => {
					await diff.pressBeyondEnd("    });", 40);
					const anchor = await diff.anchor();
					await diff.release();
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
			const text = await harness.readDiffText(
				CROSSES_TEN,
				NUMBERED,
				view,
				context,
				async (diff) => {
					await diff.dragFromEndTo("    });", "    let app: App;");
					return diff.copy();
				},
			);

			expect(text).toBe(copied);
		},
	);
});

describe("diff line breaks", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	const covered = (lines: string[]) =>
		lines.map((line, index) => ({
			line,
			reachesEdge: index < lines.length - 1,
		}));

	test.for([
		{
			view: "inline",
			lines: covered([
				"    let app: App;",
				"",
				"    let other: App;",
				"    beforeEach(() => {",
				"        app = new App();",
				"    });",
			]),
		},
		{
			view: "split",
			lines: covered([
				"    let app: App;",
				"",
				"    beforeEach(() => {",
				"        app = new App();",
				"    });",
			]),
		},
		{
			view: "file",
			lines: covered([
				"    let app: App;",
				"    let other: App;",
				"    beforeEach(() => {",
				"        app = new App();",
				"    });",
			]),
		},
	] as const)(
		"carries a $view selection to the code's right edge on every line whose break it covers",
		async ({ view, lines }, context) => {
			const reach = await harness.readDiffText(
				CROSSES_TEN,
				NUMBERED,
				view,
				context,
				async (diff) => {
					await diff.dragFromEndTo("    });", "    let app: App;");
					return diff.selectionReach();
				},
			);

			expect(reach).toEqual(lines);
		},
	);

	test.for(["inline", "split"] as const)(
		"keeps every short %s line on one line with word wrap on",
		async (view, context) => {
			const counts = await harness.readDiffText(
				CROSSES_TEN,
				NUMBERED,
				view,
				context,
				async (diff) => {
					await diff.wrap();
					return diff.lineCounts();
				},
			);

			expect(Object.values(counts).length).toBeGreaterThan(5);
			for (const [line, count] of Object.entries(counts))
				expect({ line, count }).toEqual({ line, count: 1 });
		},
	);
});
