import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { diffText, mergeText } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { AFTER, BEFORE, EDITED, FILE } from "./sample-diffs.js";

describe("copying code", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: ["10-nested-conflict"], pages: 1 });
	});
	afterAll(() => suite.teardown());

	const MESSAGE = "rename the previous constant";
	const COMMENT = "Renamed it to say more.";
	const COMMITTED: RepoSpec = {
		steps: [...EDITED.steps, { step: "commit", message: MESSAGE }],
	};
	const DIFFED =
		"const start = 1;\nconst previous = 2;\nconst current = 2;\n\nconst finish = 3;\n";

	test("stops at the code's last line before a comment a drag runs into", async (context) => {
		const copied = await harness.open(
			context,
			diffText(COMMITTED, FILE, "commit"),
			async (diff) => {
				await diff.comments.addToHunk(COMMENT);
				return diff.dragIntoProse("const start = 1;", COMMENT);
			},
		);

		expect(copied.trimEnd()).toBe(
			"const start = 1;\nconst previous = 2;\nconst current = 2;",
		);
	});

	test("leaves the code out of a drag that starts in a comment", async (context) => {
		const copied = await harness.open(
			context,
			diffText(COMMITTED, FILE, "commit"),
			async (diff) => {
				await diff.comments.addToHunk(COMMENT);
				return diff.dragFromProse(COMMENT, "const finish = 3;");
			},
		);

		expect(copied.trimEnd()).toBe(COMMENT);
	});

	test("keeps a drag out of the merge editor's other pane", async (context) => {
		const copied = await harness.open(
			context,
			mergeText("nested-conflict", "src/services/auth/permissions.ts"),
			(merge) =>
				merge.dragIntoIncoming(
					"export type Action",
					"export interface Permission",
				),
		);

		expect(copied).not.toContain("moderate");
		expect(copied).not.toContain("\t");
	});

	describe("after Select All", () => {
		test("takes the diff the last press was in and nothing beside it", async (context) => {
			const copied = await harness.open(
				context,
				diffText(COMMITTED, FILE, "commit"),
				async (diff) => {
					await diff.comments.addToHunk(COMMENT);
					return diff.selectAllFrom("const start = 1;");
				},
			);

			expect(copied).toBe(DIFFED);
		});

		describe("in a diff longer than the list draws", () => {
			const lines = Array.from(
				{ length: 240 },
				(_, index) => `const line${index} = ${index};`,
			);
			const long: RepoSpec = {
				steps: [
					{ step: "file", path: FILE, content: BEFORE },
					{ step: "commit", message: "base" },
					{
						step: "file",
						path: FILE,
						content: `${AFTER}${lines.join("\n")}\n`,
					},
				],
			};

			test("takes the lines out of view", async (context) => {
				const copied = await harness.open(
					context,
					diffText(long, FILE, "inline"),
					(diff) => diff.selectAllFrom("const start = 1;"),
				);

				expect(copied).toBe(`${DIFFED}${lines.join("\n")}\n`);
			});

			test("keeps every line selected while the list scrolls", async (context) => {
				const copied = await harness.open(
					context,
					diffText(long, FILE, "inline"),
					async (diff) => {
						await diff.selectAllFrom("const start = 1;");
						await diff.selection.scrollToEnd("const line239");

						return diff.selection.copy();
					},
				);

				expect(copied).toBe(`${DIFFED}${lines.join("\n")}\n`);
			});
		});

		test("leaves the code out when the last press was in prose", async (context) => {
			const selected = await harness.open(
				context,
				diffText(COMMITTED, FILE, "commit"),
				async (diff) => {
					await diff.comments.addToHunk(COMMENT);
					return diff.selectAllFromProse(COMMENT);
				},
			);

			expect(selected.split(/\n+/)).toEqual([COMMENT, MESSAGE]);
		});
	});
});
