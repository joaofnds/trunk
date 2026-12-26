import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { diffText, mergeText, reviewExcerpt } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { BEFORE, CROSSES_TEN, FILE, NUMBERED } from "./sample-diffs.js";

describe("diff line breaks", () => {
	const suite = new SuiteHarness(process.stderr);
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
			const reach = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
				async (diff) => {
					await diff.selection.dragFromEndTo("    });", "    let app: App;");
					return diff.selection.reach();
				},
			);

			expect(reach).toEqual(lines);
		},
	);

	const WIDE = `const wide = "${"w".repeat(3000)}";`;
	const SHORT = "const a = 1;\nconst b = 2;\n";
	const WIDE_ADDED: RepoSpec = {
		steps: [
			{ step: "file", path: FILE, content: SHORT },
			{ step: "commit", message: "base" },
			{ step: "file", path: FILE, content: `${SHORT}${WIDE}\n` },
		],
	};

	test.for(["inline", "split", "file"] as const)(
		"carries a %s selection's break to the right edge of code wider than two thousand columns",
		async (view, context) => {
			const reach = await harness.open(
				context,
				diffText(WIDE_ADDED, FILE, view),
				async (diff) => {
					await diff.selection.dragFromEndTo("const b = 2;", "const a = 1;");
					return diff.selection.reach();
				},
			);

			expect(reach).toEqual(covered(["const a = 1;", "const b = 2;"]));
		},
	);

	test.for(["inline", "split"] as const)(
		"ends each %s line's last line box with its break when word wrap is on",
		async (view, context) => {
			const marks = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
				async (diff) => {
					await diff.wrap();
					return diff.layout.marksOnTheirOwnLine();
				},
			);

			expect(marks.cells).toBeGreaterThan(5);
			expect(marks.wrapped).toEqual([]);
		},
	);
});

describe("review excerpt line breaks", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	const LONG = `    const note = "${"long ".repeat(40)}";`;
	const greet = (body: string) => [
		"function greet() {",
		'    const name = "app";',
		body,
		"",
		"    return name;",
		"}",
	];
	const added = (lines: string[]): RepoSpec => ({
		steps: [
			{ step: "file", path: FILE, content: BEFORE },
			{ step: "commit", message: "base" },
			{
				step: "file",
				path: FILE,
				content: `${BEFORE}\n${lines.join("\n")}\n`,
			},
		],
	});

	test("carries a selection to the excerpt's right edge on every line whose break it covers, and copies the lines", async (context) => {
		const lines = greet('    const greeting = "hello";');
		const { reach, copied } = await harness.open(
			context,
			reviewExcerpt(added(lines), FILE),
			async (excerpt) => {
				await excerpt.selection.dragFromEndTo("}", "function greet() {");
				return {
					reach: await excerpt.selection.reach(),
					copied: await excerpt.selection.copy(),
				};
			},
		);

		expect(reach).toEqual(
			lines.map((line, index) => ({
				line,
				reachesEdge: index < lines.length - 1,
			})),
		);
		expect(copied).toBe(lines.join("\n"));
	});

	test("cuts only a line too long for the card, with an ellipsis", async (context) => {
		const cut = await harness.open(
			context,
			reviewExcerpt(added(greet(LONG)), FILE),
			(excerpt) => excerpt.layout.linesCut(),
		);

		expect(cut).toEqual([LONG]);
	});
});

const CONFLICTED = "src/services/auth/permissions.ts";
const ACTION = 'export type Action = "read" | "write" | "delete" | "admin";';
const PERMISSION = "export interface Permission {";

describe("merge editor line breaks", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: ["10-nested-conflict"], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("carries a selection to the code's right edge on every line whose break it covers, and copies the lines", async (context) => {
		const { reach, copied } = await harness.open(
			context,
			mergeText("nested-conflict", CONFLICTED),
			async (merge) => {
				await merge.selection.dragFromEndTo(PERMISSION, ACTION, 8);
				return {
					reach: await merge.selection.reach(),
					copied: await merge.selection.copy(),
				};
			},
		);

		expect(reach).toEqual([
			{ line: ACTION, reachesEdge: true },
			{ line: "", reachesEdge: true },
			{ line: PERMISSION, reachesEdge: false },
		]);
		expect(copied).toBe(`${ACTION}\n\n${PERMISSION}`);
	});

	test("scrolls no wider than its code", async (context) => {
		const extent = await harness.open(
			context,
			mergeText("nested-conflict", CONFLICTED),
			(merge) => merge.layout.scrollExtent(),
		);

		expect(extent.scrollWidth).toBeLessThanOrEqual(extent.surfaceWidth);
	});

	test("ends each line's last line box with its break when word wrap is on", async (context) => {
		const marks = await harness.open(
			context,
			mergeText("nested-conflict", CONFLICTED),
			async (merge) => {
				await merge.wrap();
				return merge.layout.marksOnTheirOwnLine();
			},
		);

		expect(marks.cells).toBeGreaterThan(5);
		expect(marks.wrapped).toEqual([]);
	});
});
