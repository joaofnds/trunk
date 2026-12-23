import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { diffText, mergeText, reviewExcerpt } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { markdownDiff } from "./markdown-comment-driver.js";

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

	test.for(["inline", "split"] as const)(
		"keeps each token's own color over a translucent fill in a %s selection",
		async (view, context) => {
			const styles = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.dragFromEndTo("const finish = 3;", "const start = 1;");
					return diff.selectionStyles();
				},
			);

			expect(styles.length).toBeGreaterThan(4);
			expect(
				styles.filter(({ ink, selectedInk }) => selectedInk !== ink),
			).toEqual([]);
			expect(
				styles.filter(({ fillAlpha }) => fillAlpha <= 0 || fillAlpha >= 1),
			).toEqual([]);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"gives every line of a %s diff a box its full height, so the selection meets the next line",
		async (view, context) => {
			const short = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.linesWithoutFullHeightBox(),
			);

			expect(short).toEqual([]);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"lets a held press in a %s diff reach the line under the comment action",
		async (view, context) => {
			const action = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.dragOntoCommentAction("const current = 2;");
					return diff.commentActions();
				},
			);

			expect(action.map((name) => name.trim())).toEqual(["Comment on 2 lines"]);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"opens a comment from a click on the action once the press that made a %s range is released",
		async (view, context) => {
			const opened = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.dragOntoCommentAction("const current = 2;");
					return diff.commentOnSelection();
				},
			);

			expect(opened).toContain(`textbox "Comment"`);
		},
	);

	test("greys the selection while the window is in the background and restores it on return, as macOS does", async (context) => {
		const fills = await harness.open(
			context,
			diffText(EDITED, FILE, "inline"),
			async (diff) => {
				await diff.windowFocus(true);
				await diff.dragFromEndTo("const finish = 3;", "const start = 1;");
				const front = await diff.selectionFillTurns("--color-selection");

				await diff.windowFocus(false);
				const background = await diff.selectionFillTurns(
					"--color-selection-inactive",
				);

				await diff.windowFocus(true);
				const returned = await diff.selectionFillTurns("--color-selection");
				return { front, background, returned };
			},
		);

		expect(fills.background).not.toBe(fills.front);
		expect(fills.returned).toBe(fills.front);
	});

	test("paints a split selection on the side it starts and leaves the other side unpainted", async (context) => {
		const otherSide = await harness.open(
			context,
			diffText(CROSSES_TEN, NUMBERED, "split"),
			async (diff) => {
				const line = "        app = new App();";
				const old = await diff.rowEnd(line, "old");
				const before = await diff.rowEnd(line, "new");

				await diff.dragFromEndTo("    });", "    let other: App;");
				await diff.rowEndRepaints(line, "old", old);

				return { before, after: await diff.rowEnd(line, "new") };
			},
		);

		expect(otherSide.after.equals(otherSide.before)).toBe(true);
	});

	test("starts a split selection on the other side after one on the first", async (context) => {
		const copied = await harness.open(
			context,
			diffText(CROSSES_TEN, NUMBERED, "split"),
			async (diff) => {
				await diff.dragFromEndTo("    });", "    let app: App;", 40, "old");
				await diff.dragFromEndTo("    });", "    let app: App;", 40, "new");
				return diff.copy();
			},
		);

		expect(copied).toBe(
			"    let app: App;\n    let other: App;\n    beforeEach(() => {\n        app = new App();\n    });",
		);
	});

	test.for(["inline", "split", "file"] as const)(
		"keeps a %s selection's first line when scrolling takes it out of view, and paints and copies from it",
		async (view, context) => {
			const lines = Array.from(
				{ length: 240 },
				(_, index) =>
					`const line${String(index + 1).padStart(3, "0")} = ${index};`,
			);
			const repo: RepoSpec = {
				steps: [
					{ step: "file", path: FILE, content: "" },
					{ step: "commit", message: "base" },
					{ step: "file", path: FILE, content: `${lines.join("\n")}\n` },
				],
			};

			const { anchor, reach, copied } = await harness.open(
				context,
				diffText(repo, FILE, view),
				async (diff) => {
					await diff.dragFromEndTo("const line001", "const line005");
					await diff.scrollToEnd("const line239");
					await diff.extendToEnd("const line239");
					return {
						anchor: await diff.anchor(),
						reach: await diff.selectionReach(),
						copied: await diff.copy(),
					};
				},
			);

			expect(anchor).toEqual({ line: lines[0], column: lines[0].length });
			expect(reach.at(0)).toEqual({ line: lines[0], reachesEdge: true });
			expect(reach.at(-1)).toEqual({ line: lines[238], reachesEdge: false });
			expect(reach.slice(1, -1).every(({ reachesEdge }) => reachesEdge)).toBe(
				true,
			);
			expect(copied).toBe(`\n${lines.slice(1, 239).join("\n")}`);
		},
	);

	test("carries a selection through word wrap to each line's edge", async (context) => {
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

		const { reach, copied } = await harness.open(
			context,
			diffText(repo, FILE, "inline"),
			async (diff) => {
				await diff.wrap();
				await diff.dragFromEndTo("const finish = 3;", "const start = 1;");
				return {
					reach: await diff.selectionReach(),
					copied: await diff.copy(),
				};
			},
		);

		expect(reach.map(({ reachesEdge }) => reachesEdge)).toEqual([
			true,
			true,
			true,
			true,
			false,
		]);
		expect(copied).toBe(
			`const start = 1;\nconst previous = 2;\n${longLine}\n\nconst finish = 3;`,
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
		"draws %s code in the app's monospace font",
		async (view, context) => {
			const { drawn, token } = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				(diff) => diff.codeFamilies(),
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
				(diff) => diff.codeStarts(),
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
			const text = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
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
			const reach = await harness.open(
				context,
				diffText(CROSSES_TEN, NUMBERED, view),
				async (diff) => {
					await diff.dragFromEndTo("    });", "    let app: App;");
					return diff.selectionReach();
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
					await diff.dragFromEndTo("const b = 2;", "const a = 1;");
					return diff.selectionReach();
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
					return diff.marksOnTheirOwnLine();
				},
			);

			expect(marks.cells).toBeGreaterThan(5);
			expect(marks.wrapped).toEqual([]);
		},
	);
});

describe("review excerpt line breaks", () => {
	const suite = new SuiteHarness();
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
			{ step: "file", path: FILE, content: before },
			{ step: "commit", message: "base" },
			{
				step: "file",
				path: FILE,
				content: `${before}\n${lines.join("\n")}\n`,
			},
		],
	});

	test("carries a selection to the excerpt's right edge on every line whose break it covers, and copies the lines", async (context) => {
		const lines = greet('    const greeting = "hello";');
		const { reach, copied } = await harness.open(
			context,
			reviewExcerpt(added(lines), FILE),
			async (excerpt) => {
				await excerpt.dragFromEndTo("}", "function greet() {");
				return {
					reach: await excerpt.selectionReach(),
					copied: await excerpt.copy(),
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
			(excerpt) => excerpt.linesCut(),
		);

		expect(cut).toEqual([LONG]);
	});
});

const CONFLICTED = "src/services/auth/permissions.ts";
const ACTION = 'export type Action = "read" | "write" | "delete" | "admin";';
const PERMISSION = "export interface Permission {";

describe("merge editor line breaks", () => {
	const suite = new SuiteHarness();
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
				await merge.dragFromEndTo(PERMISSION, ACTION, 8);
				return {
					reach: await merge.selectionReach(),
					copied: await merge.copy(),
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
			(merge) => merge.scrollExtent(),
		);

		expect(extent.scrollWidth).toBeLessThanOrEqual(extent.surfaceWidth);
	});

	test("ends each line's last line box with its break when word wrap is on", async (context) => {
		const marks = await harness.open(
			context,
			mergeText("nested-conflict", CONFLICTED),
			async (merge) => {
				await merge.wrap();
				return merge.marksOnTheirOwnLine();
			},
		);

		expect(marks.cells).toBeGreaterThan(5);
		expect(marks.wrapped).toEqual([]);
	});
});

describe("prose selection", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	const SENTENCE = "Ship it with care and just release.";
	const README: RepoSpec = {
		steps: [
			{ step: "file", path: "initial.txt", content: "base\n" },
			{ step: "commit", message: "base" },
			{
				step: "file",
				path: "README.md",
				content: "# Notes\n\nShip it with **care** and `just release`.\n",
			},
		],
	};

	test("selects rendered Markdown natively, keeping each element's own color under the selection fill", async (context) => {
		const selection = await harness.open(
			context,
			markdownDiff(README, "README.md"),
			async (diff) => {
				await diff.showRendered(SENTENCE);
				return diff.selectRendered(SENTENCE);
			},
		);

		expect(selection).toEqual({
			selected: SENTENCE,
			recolored: [],
			filledWithSelection: true,
		});
	});

	const COMMITTED: RepoSpec = {
		steps: [
			...EDITED.steps,
			{ step: "commit", message: "rename the previous constant" },
		],
	};
	const LAST_PARAGRAPH = "Should the name say what it holds?";

	test("selects only the paragraph a triple click lands on in a comment, with the commit message after the diff", async (context) => {
		const selected = await harness.open(
			context,
			diffText(COMMITTED, FILE, "commit"),
			async (diff) => {
				await diff.commentOnHunk(`Renamed it.\n\n${LAST_PARAGRAPH}`);
				return diff.tripleClickProse(LAST_PARAGRAPH);
			},
		);

		expect(selected).toBe(LAST_PARAGRAPH);
	});

	test("selects only the line a triple click lands on, with the commit message after the diff", async (context) => {
		const selected = await harness.open(
			context,
			diffText(COMMITTED, FILE, "commit"),
			(diff) => diff.tripleClickLine("const start = 1;"),
		);

		expect(selected.trimEnd()).toBe("const start = 1;");
	});

	test("selects a comment's text natively, keeping its own color under the selection fill", async (context) => {
		const selection = await harness.open(
			context,
			reviewExcerpt(EDITED, FILE),
			(excerpt) => excerpt.selectProse("Root comment"),
		);

		expect(selection).toEqual({
			selected: "Root comment",
			recolored: [],
			filledWithSelection: true,
		});
	});
});
