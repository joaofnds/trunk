import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { diffText, reviewExcerpt } from "./diff-text-views.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { markdownDiff } from "./markdown-comment-driver.js";
import { EDITED, FILE } from "./sample-diffs.js";

describe("prose selection", () => {
	const suite = new SuiteHarness(process.stderr);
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
				await diff.comments.addToHunk(`Renamed it.\n\n${LAST_PARAGRAPH}`);
				return diff.tripleClickProse(LAST_PARAGRAPH);
			},
		);

		expect(selected).toBe(LAST_PARAGRAPH);
	});

	test("selects only the line a triple click lands on, with the commit message after the diff", async (context) => {
		const selected = await harness.open(
			context,
			diffText(COMMITTED, FILE, "commit"),
			(diff) => diff.selection.tripleClickLine("const start = 1;"),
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
