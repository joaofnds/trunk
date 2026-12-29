import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { diffText, mergeText, reviewExcerpt } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import {
	AFTER,
	BEFORE,
	CROSSES_TEN,
	EDITED,
	FILE,
	NESTED,
	NUMBERED,
} from "./sample-diffs.js";

/** WebKit varies a gradient's fill by a level or two from pixel to pixel. */
const DITHER = 2;

describe("diff text selection", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: ["10-nested-conflict"], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for(["inline", "split"] as const)(
		"keeps each token's own color over a translucent fill in a %s selection",
		async (view, context) => {
			const styles = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.selection.dragFromEndTo(
						"const finish = 3;",
						"const start = 1;",
					);
					return diff.selection.styles();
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
		"fills every line a %s selection covers from its top to its bottom",
		async (view, context) => {
			const change = await harness.open(
				context,
				diffText(NESTED, FILE, view),
				async (diff) => {
					await diff.selection.dragFromEndTo("    third();", "    first();");
					return diff.selection.colorChangeDown("    first();", "    third();");
				},
			);

			expect(change).toBeLessThanOrEqual(DITHER);
		},
	);

	test("fills a word that grows on disk in a line selected in part", async (context) => {
		const { fill, word } = await harness.open(
			context,
			diffText(EDITED, FILE, "inline"),
			async (diff) => {
				await diff.selection.dragFromEndTo("const current = 2;", "const start");
				await diff.editFile(FILE, AFTER.replace("current", "currentCount"));

				return diff.selection.fillOfWord("currentCount");
			},
		);

		expect(fill).toBeCloseTo(word, 1);
	});

	test("fills every line a selection covers in a comment's excerpt", async (context) => {
		const change = await harness.open(
			context,
			reviewExcerpt(NESTED, FILE),
			async (excerpt) => {
				await excerpt.selection.dragFromEndTo("    third();", "    first();");
				return excerpt.selection.colorChangeDown(
					"    first();",
					"    third();",
				);
			},
		);

		expect(change).toBeLessThanOrEqual(DITHER);
	});

	test("fills every line a selection covers in the merge editor", async (context) => {
		const change = await harness.open(
			context,
			mergeText("nested-conflict", "src/services/auth/permissions.ts"),
			async (merge) => {
				await merge.selection.dragFromEndTo(
					"  actions: Action[]",
					"  resource: string",
				);
				return merge.selection.colorChangeDown(
					"  resource: string",
					"  actions: Action[]",
				);
			},
		);

		expect(change).toBeLessThanOrEqual(DITHER);
	});

	test.for(["inline", "split", "file"] as const)(
		"lets a held press in a %s diff reach the line under the comment action",
		async (view, context) => {
			const action = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.comments.dragOntoAction("const current = 2;");
					return diff.comments.actions();
				},
			);

			expect(action.map((name) => name.trim())).toEqual(["Comment on 2 Lines"]);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"opens a comment from a click on the action once the press that made a %s range is released",
		async (view, context) => {
			const opened = await harness.open(
				context,
				diffText(EDITED, FILE, view),
				async (diff) => {
					await diff.comments.dragOntoAction("const current = 2;");
					return diff.comments.openOnSelection();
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
				await diff.selection.dragFromEndTo(
					"const finish = 3;",
					"const start = 1;",
				);
				const front = await diff.selection.fillTurns("--color-selection");

				await diff.windowFocus(false);
				const background = await diff.selection.fillTurns(
					"--color-selection-inactive",
				);

				await diff.windowFocus(true);
				const returned = await diff.selection.fillTurns("--color-selection");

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
				const old = await diff.selection.rowEnd(line, "old");
				const before = await diff.selection.rowEnd(line, "new");

				await diff.selection.dragFromEndTo("    });", "    let other: App;");
				await diff.selection.rowEndRepaints(line, "old", old);

				return { before, after: await diff.selection.rowEnd(line, "new") };
			},
		);

		expect(otherSide.after.equals(otherSide.before)).toBe(true);
	});

	test("starts a split selection on the other side after one on the first", async (context) => {
		const copied = await harness.open(
			context,
			diffText(CROSSES_TEN, NUMBERED, "split"),
			async (diff) => {
				await diff.selection.dragFromEndTo(
					"    });",
					"    let app: App;",
					40,
					"old",
				);
				await diff.selection.dragFromEndTo(
					"    });",
					"    let app: App;",
					40,
					"new",
				);

				return diff.selection.copy();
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
					await diff.selection.dragFromEndTo("const line001", "const line005");
					await diff.selection.scrollToEnd("const line239");
					await diff.selection.extendToEnd("const line239");

					return {
						anchor: await diff.selection.anchor(),
						reach: await diff.selection.reach(),
						copied: await diff.selection.copy(),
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
				{ step: "file", path: FILE, content: BEFORE },
				{ step: "commit", message: "base" },
				{
					step: "file",
					path: FILE,
					content: AFTER.replace("const current = 2;", longLine),
				},
			],
		};

		const { reach, copied } = await harness.open(
			context,
			diffText(repo, FILE, "inline"),
			async (diff) => {
				await diff.wrap();
				await diff.selection.dragFromEndTo(
					"const finish = 3;",
					"const start = 1;",
				);

				return {
					reach: await diff.selection.reach(),
					copied: await diff.selection.copy(),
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
