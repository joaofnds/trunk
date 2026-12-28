import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { writingBoxes } from "./writing-boxes-driver.js";

describe("the boxes a review and a commit are written in", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for([1, 1.5])(
		"stay still sideways while they show their hint, at a zoom of %d",
		async (zoom, context) => {
			await harness.open(context, writingBoxes, async (boxes) => {
				expect(await boxes.sidewaysScroll(zoom)).toEqual([
					{ name: "Reply", by: 0 },
					{ name: "Comment", by: 0 },
					{ name: "Description", by: 0 },
				]);
			});
		},
	);

	test("stretch a comment's card across its row", async (context) => {
		await harness.open(context, writingBoxes, async (boxes) => {
			expect(await boxes.sidesOfCommentCard()).toEqual({ left: 12, right: 8 });
		});
	});

	test("rest a reply at the height of a control", async (context) => {
		await harness.open(context, writingBoxes, async (boxes) => {
			expect(await boxes.restingHeight("Reply")).toBe(28);
		});
	});

	test.for([
		{ name: "Reply", lines: 1, height: 80, scrolls: false },
		{ name: "Reply", lines: 10, height: 208, scrolls: false },
		{ name: "Reply", lines: 40, height: 300, scrolls: true },
		{ name: "Comment", lines: 1, height: 80, scrolls: false },
		{ name: "Comment", lines: 10, height: 216, scrolls: false },
		{ name: "Comment", lines: 40, height: 300, scrolls: true },
	])(
		"draw $name $height tall around $lines lines",
		async ({ name, lines, height, scrolls }, context) => {
			await harness.open(context, writingBoxes, async (boxes) => {
				expect(await boxes.heightHolding(name, lines)).toEqual({
					height,
					scrolls,
				});
			});
		},
	);

	test.for([1, 10, 40])(
		"keep the code clear of a comment %d lines long",
		async (lines, context) => {
			await harness.open(context, writingBoxes, async (boxes) => {
				await boxes.heightHolding("Comment", lines);

				expect(await boxes.gapUnderComment()).toBe(0);
			});
		},
	);

	test("hold a comment's card still while a shorter preview shows", async (context) => {
		await harness.open(context, writingBoxes, async (boxes) => {
			await boxes.write("Comment", 10);
			const written = await boxes.commentHeight();

			await boxes.preview();

			expect(await boxes.commentHeight()).toBe(written);
		});
	});

	test("keep a comment's buttons in view as it outgrows the pane", async (context) => {
		await harness.open(context, writingBoxes, async (boxes) => {
			await boxes.write("Comment", 40);

			expect(await boxes.submitInView()).toBe(true);
		});
	});
});
