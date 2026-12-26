import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { CAPTURES_AT_ONCE } from "./captures.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { inlineReview, withRange } from "./inline-review-driver.js";

const FILE = "src/review.txt";
const ILLUSTRATION = "https://trunk-review.test.invalid/history.svg";
const RECENT = ["Reply 2", "Reply 3", "Reply 4", "Reply 5"];
const lines = Array.from({ length: 12 }, (_, index) => `Line ${index + 1}`);
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: `${lines.join("\n")}\n` },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: `${lines.with(2, "Edited line").join("\n")}\n`,
		},
	],
};

const SHORT_RANGE: RepoSpec = {
	steps: [
		{
			step: "file",
			path: FILE,
			content:
				'apps=(\n  "/Applications/Zed.app"\n  "/System/Applications/Mail.app"\n)\n',
		},
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: [
				"apps=(",
				'  "/Applications/Zed.app"',
				'  "/Applications/Trunk.app"',
				'  "/Applications/Claude.app"',
				'  "/Applications/T3 Code (Beta).app"',
				'  "/Applications/Obsidian.app"',
				'  "/System/Applications/Mail.app"',
				")",
				"",
			].join("\n"),
		},
	],
};

describe.concurrent("inline review history", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: CAPTURES_AT_ONCE });
	});

	afterAll(() => suite.teardown());

	test("joins the line range directly to the comment in both layouts", async (context) => {
		await harness.open(
			context,
			inlineReview(SHORT_RANGE, FILE, []),
			async (review) => {
				expect(
					await review.rangeEdgeMeetsCard(4, "Comment on after lines 3–6"),
				).toBe(true);

				await review.switchToUnified();

				expect(await review.rangeEdgeMeetsCard(4, "Comment on lines 3–6")).toBe(
					true,
				);

				await review.foldRange();

				expect(await review.rangeEdgeMeetsCard(4, "Comment on lines 3–6")).toBe(
					true,
				);

				await review.showFullFile();

				expect(await review.rangeEdgeMeetsCard(4, "Comment on lines 3–6")).toBe(
					true,
				);
			},
		);
	});

	describe.for([6, 8])("overlapping threads ending on 6 and %i", (end) => {
		const first = "Comment on lines 3–6";
		const second = `Comment on lines 5–${end}`;
		const tracedByFirst = [3, 4, 5, 6];
		const tracedBySecond = end === 6 ? [5, 6] : [5, 6, 7, 8];
		const resting = [
			{
				scope: first,
				underLine: 6,
				adjacent: true,
				tracedLines: [],
				sharesEdge: false,
				folded: false,
			},
			{
				scope: second,
				underLine: end,
				adjacent: true,
				tracedLines: [],
				sharesEdge: false,
				folded: false,
			},
		];
		const overlapping = withRange(inlineReview(SHORT_RANGE, FILE, []), 5, end);

		test("each rest under their own last line", async (context) => {
			await harness.open(context, overlapping, async (review) => {
				expect(await review.paintedRanges()).toEqual(resting);
			});
		});

		test("trace only the lines of the one under the pointer", async (context) => {
			await harness.open(context, overlapping, async (review) => {
				await review.hoverRange(first);

				expect(await review.paintedRanges()).toEqual([
					{ ...resting[0], tracedLines: tracedByFirst, sharesEdge: true },
					resting[1],
				]);
			});
		});

		test("trace only the lines of the one the keyboard reached, over the one under the pointer", async (context) => {
			await harness.open(context, overlapping, async (review) => {
				await review.hoverRange(first);

				const stillHovered = await review.tabBetweenRanges(first, second);

				expect(stillHovered).toBe(true);
				expect(await review.paintedRanges()).toEqual([
					resting[0],
					{ ...resting[1], tracedLines: tracedBySecond, sharesEdge: true },
				]);
			});
		});

		test("trace the one under the pointer again once the pointer moves", async (context) => {
			await harness.open(context, overlapping, async (review) => {
				await review.hoverRange(first);
				await review.tabBetweenRanges(first, second);

				await review.hoverRange(first, true);

				expect(await review.paintedRanges()).toEqual([
					{ ...resting[0], tracedLines: tracedByFirst, sharesEdge: true },
					resting[1],
				]);
			});
		});

		test("rest again after an edit of one is cancelled", async (context) => {
			await harness.open(context, overlapping, async (review) => {
				await review.cancelRangeEdit(first);

				expect(await review.paintedRanges()).toEqual(resting);
			});
		});

		test("fold one at a time", async (context) => {
			await harness.open(context, overlapping, async (review) => {
				await review.foldRange(first);

				expect(await review.paintedRanges()).toMatchObject([
					{ scope: first, underLine: 6, folded: true },
					{ scope: second, underLine: end, folded: false },
				]);
			});
		});
	});

	test("shows the entire scope on a long-range comment without a jump control", async (context) => {
		const longRange: RepoSpec = {
			steps: [
				{ step: "file", path: FILE, content: "Before\n" },
				{ step: "commit", message: "base" },
				{
					step: "file",
					path: FILE,
					content:
						"Before\n" +
						Array.from(
							{ length: 60 },
							(_, index) => `Added line ${index + 2}\n`,
						).join(""),
				},
			],
		};

		await harness.open(
			context,
			inlineReview(longRange, FILE, []),
			async (review) => {
				await review.scrollToEnd();

				expect(
					await review.rangePresentation("Comment on after lines 2–61"),
				).toEqual({ staticScope: true, returnControl: false });
			},
		);
	});

	test("shows how to edit a comment and a reply without the pointer", async (context) => {
		await harness.open(
			context,
			inlineReview(EDITED, FILE, ["Reply 1"]),
			async (review) => {
				expect(await review.restingEdits()).toEqual([
					"Edit comment",
					"Delete comment",
					"Edit reply",
					"Delete reply",
				]);
			},
		);
	});

	describe("when the expanded history fits within the viewport", () => {
		const REPLIES = [prose(4), ...RECENT];

		test("reaches the latest reply and composer", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, REPLIES),
				async (review) => {
					await review.expandEarlierReplies("Reply 1");

					await review.scrollToEnd();

					expect(await review.tail("Reply 5")).toEqual({
						latestReply: true,
						composer: true,
						scrollable: false,
					});
				},
			);
		});

		test("keeps both in view when the history is collapsed from the keyboard", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, REPLIES),
				async (review) => {
					await review.expandEarlierReplies("Reply 1");
					await review.scrollToEnd();

					await review.collapseEarlierRepliesFromKeyboard();

					expect(await review.earlierRepliesToggleHasFocus()).toBe(true);
					expect(await review.tail("Reply 5")).toEqual({
						latestReply: true,
						composer: true,
						scrollable: false,
					});
				},
			);
		});
	});

	describe("when the expanded history spans several viewports", () => {
		const REPLIES = [prose(64), ...RECENT];
		const READ = "Paragraph 32.";

		test("keeps the paragraph being read in place when an image above it loads", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, [illustrated(64), ...RECENT]),
				async (review) => {
					const showImage = await review.delayIllustration(ILLUSTRATION);
					await review.expandEarlierReplies("Reply 1");
					await review.readFromParagraph(READ, 4);
					const before = await review.paragraphPosition(READ);

					await showImage();
					await review.scrollLimitGrows(READ, before.scrollLimit);

					const after = await review.paragraphPosition(READ);
					expect(Math.abs(before.offset - 4)).toBeLessThan(1);
					expect(Math.abs(after.offset - before.offset)).toBeLessThan(1);
				},
			);
		});

		test("moves the paragraph being read by the scroll alone when an image above it loads meanwhile", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, [illustrated(64), ...RECENT]),
				async (review) => {
					const showImage = await review.delayIllustration(ILLUSTRATION);
					await review.expandEarlierReplies("Reply 1");
					await review.readFromParagraph(READ, 40);
					const before = await review.paragraphPosition(READ);
					await review.scrollAsImageLoads(20);

					await showImage();
					await review.scrollLimitGrows(READ, before.scrollLimit);

					const after = await review.paragraphPosition(READ);
					expect(Math.abs(before.offset - after.offset - 20)).toBeLessThan(1);
				},
			);
		});

		test("keeps the paragraph being read in place in the unified layout", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, REPLIES),
				async (review) => {
					await review.expandEarlierReplies("Reply 1");
					await review.readFromParagraph(READ, 4);
					const before = await review.paragraphPosition(READ);

					await review.switchToUnified();

					const after = await review.paragraphPosition(READ);
					expect(Math.abs(after.offset - before.offset)).toBeLessThan(1);
				},
			);
		});

		test("reaches the latest reply and composer", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, REPLIES),
				async (review) => {
					await review.expandEarlierReplies("Reply 1");

					await review.scrollToEnd();

					expect(await review.tail("Reply 5")).toEqual({
						latestReply: true,
						composer: true,
						scrollable: true,
					});
				},
			);
		});

		test("returns to the recent replies", async (context) => {
			await harness.open(
				context,
				inlineReview(EDITED, FILE, REPLIES),
				async (review) => {
					await review.expandEarlierReplies("Reply 1");
					await review.scrollToEnd();

					await review.backToRecentReplies();

					expect(await review.focusedReply()).toBe("Reply 3");
					expect(await review.replyTexts()).toEqual([
						"Reply 3",
						"Reply 4",
						"Reply 5",
					]);
					expect(await review.tail("Reply 5")).toEqual({
						latestReply: true,
						composer: true,
						scrollable: false,
					});
				},
			);
		});
	});
});

function prose(count: number): string {
	return paragraphs(count).join("\n\n");
}

function illustrated(count: number): string {
	return paragraphs(count)
		.toSpliced(1, 0, `![Illustration](${ILLUSTRATION})`)
		.join("\n\n");
}

function paragraphs(count: number): string[] {
	const later = Array.from(
		{ length: count - 1 },
		(_, index) => `Paragraph ${index + 2}.`,
	);
	return ["Reply 1", ...later];
}
