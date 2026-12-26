import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { colorsOf } from "./color-line.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { changesInline, newSideOfSplit } from "./markdown-tints-driver.js";

const FILE = "guide.md";
const RAIL_WIDTH = 3;

const BEFORE = `The quick brown fox.

![Old plan](before.svg)

- Steady
- Leaving soon
- Last

> - Quoted
> - Closing

Between.

- Whole list gone

End.
`;
const AFTER = `The quick red fox.

![New plan](after.svg)

- Steady
- Arriving now
- Last

> - Quoted
> - Slipped in
> - Closing

Between.

End.

- Whole list new
`;

const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: BEFORE },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: AFTER },
	],
};

describe("the changes in rendered Markdown", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("strikes a deleted word and underlines an added one, each line in its change's color", async (context) => {
		const words = await harness.open(
			context,
			changesInline(EDITED, FILE),
			async (doc) => ({
				deleted: await doc.word("brown"),
				added: await doc.word("red"),
				deletion: await doc.colorOf("--color-diff-delete"),
				addition: await doc.colorOf("--color-diff-add"),
				text: await doc.colorOf("--color-diff-text"),
			}),
		);

		expect(words.deleted).toEqual({
			line: "line-through",
			lineColor: words.deletion,
			thickness: "auto",
			color: words.text,
		});
		expect(words.added).toEqual({
			line: "underline",
			lineColor: words.addition,
			thickness: "auto",
			color: words.text,
		});
	});

	test("covers a changed picture with the rail and the tint of a changed block, and draws no line through it", async (context) => {
		const { pictures, blocks, lines } = await harness.open(
			context,
			changesInline(EDITED, FILE),
			async (doc) => ({
				pictures: [
					await doc.leftOfPicture("Old plan"),
					await doc.leftOfPicture("New plan"),
				],
				blocks: [
					await doc.acrossBlock("Whole list gone"),
					await doc.acrossBlock("Whole list new"),
				],
				lines: [
					await doc.lineOverPicture("Old plan"),
					await doc.lineOverPicture("New plan"),
				],
			}),
		);

		expect(pictures.map(colorsOf)).toEqual(blocks.map(colorsOf));
		expect(lines).toEqual(["none", "none"]);
	});

	test("draws a changed item as a changed block is drawn, one rail at the pane's edge and the tint across the rest", async (context) => {
		const { items, blocks } = await harness.open(
			context,
			changesInline(EDITED, FILE),
			async (doc) => ({
				items: [
					await doc.acrossBlock("Leaving soon"),
					await doc.acrossBlock("Arriving now"),
				],
				blocks: [
					await doc.acrossBlock("Whole list gone"),
					await doc.acrossBlock("Whole list new"),
				],
			}),
		);

		expect(items).toEqual(blocks);
		expect(blocks.map((runs) => runs.length)).toEqual([2, 2]);
		expect(blocks.map(([rail]) => rail?.length)).toEqual([
			RAIL_WIDTH,
			RAIL_WIDTH,
		]);
	});

	test("keeps a changed item's bullet and text in line with the items around it", async (context) => {
		const { changed, steady } = await harness.open(
			context,
			changesInline(EDITED, FILE),
			async (doc) => ({
				changed: await doc.textEdges("Arriving now"),
				steady: await doc.textEdges("Steady"),
			}),
		);

		expect(changed).toEqual(steady);
	});

	test("starts a quoted item's tint at its own bullet, inside the quote", async (context) => {
		const { quoted, changed, steady } = await harness.open(
			context,
			changesInline(EDITED, FILE),
			async (doc) => ({
				quoted: await doc.acrossBlock("Slipped in"),
				changed: await doc.acrossBlock("Whole list new"),
				steady: await doc.acrossBlock("Steady"),
			}),
		);

		const [page] = colorsOf(steady);
		const insideTheQuote = colorsOf(quoted).slice(2);
		expect(insideTheQuote).toEqual([page, ...colorsOf(changed), page]);
	});

	test("tints only the items that changed where the two versions stand side by side", async (context) => {
		const { steady, changed, block } = await harness.open(
			context,
			newSideOfSplit(EDITED, FILE),
			async (doc) => ({
				steady: await doc.acrossBlock("Steady"),
				changed: await doc.acrossBlock("Arriving now"),
				block: await doc.acrossBlock("Whole list new"),
			}),
		);

		expect(steady).toHaveLength(1);
		expect(changed).toEqual(block);
	});
});
