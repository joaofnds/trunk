import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { inlineReview } from "./inline-review-driver.js";

const FILE = "src/review.txt";
const ILLUSTRATION = "https://trunk-review.test.invalid/history.svg";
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
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 2 });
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

	test.for([6, 8])(
		"keeps overlapping threads ending on 6 and %i independently readable",
		async (end, context) => {
			const first = "Comment on lines 3–6";
			const second = `Comment on lines 5–${end}`;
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

			await harness.open(
				context,
				inlineReview(SHORT_RANGE, FILE, []),
				async (review) => {
					await review.switchToUnified();
					await review.addRange(5, end, "Check the application paths.");

					expect(await review.paintedRanges()).toEqual(resting);

					await review.hoverRange(first);

					expect(await review.paintedRanges()).toEqual([
						{ ...resting[0], tracedLines: [3, 4, 5, 6], sharesEdge: true },
						resting[1],
					]);

					expect(await review.tabBetweenRanges(first, second)).toBe(true);

					expect(await review.paintedRanges()).toEqual([
						resting[0],
						{
							...resting[1],
							tracedLines: end === 6 ? [5, 6] : [5, 6, 7, 8],
							sharesEdge: true,
						},
					]);

					await review.hoverRange(first, true);

					expect(await review.paintedRanges()).toEqual([
						{ ...resting[0], tracedLines: [3, 4, 5, 6], sharesEdge: true },
						resting[1],
					]);

					await review.cancelRangeEdit(first);

					expect(await review.paintedRanges()).toEqual(resting);

					await review.foldRange(first);

					expect(await review.paintedRanges()).toMatchObject([
						{ scope: first, underLine: 6, folded: true },
						{ scope: second, underLine: end, folded: false },
					]);
				},
			);
		},
	);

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

	test.for([
		{ length: "fits within the viewport", paragraphs: 4, scrollable: false },
		{ length: "spans several viewports", paragraphs: 64, scrollable: true },
	])(
		"reaches the latest reply and composer when the expanded history $length",
		async ({ paragraphs, scrollable }, context) => {
			const olderParagraphs = Array.from({ length: paragraphs }, (_, index) =>
				index === 0 ? "Reply 1" : `Paragraph ${index + 1}.`,
			);
			if (scrollable)
				olderParagraphs.splice(1, 0, `![Illustration](${ILLUSTRATION})`);
			const oldest = olderParagraphs.join("\n\n");

			await harness.open(
				context,
				inlineReview(EDITED, FILE, [
					oldest,
					"Reply 2",
					"Reply 3",
					"Reply 4",
					"Reply 5",
				]),
				async (review) => {
					const showImage = scrollable
						? await review.delayIllustration(ILLUSTRATION)
						: null;
					await review.expandEarlierReplies("Reply 1");

					if (showImage) {
						const paragraph = "Paragraph 32.";
						const offset = 4;
						await review.readFromParagraph(paragraph, offset);
						const before = await review.paragraphPosition(paragraph);
						expect(Math.abs(before.offset - offset)).toBeLessThan(1);
						await showImage();
						await review.scrollLimitGrows(paragraph, before.scrollLimit);
						const afterImage = await review.paragraphPosition(paragraph);
						expect(Math.abs(afterImage.offset - before.offset)).toBeLessThan(1);

						await review.switchToUnified();

						const after = await review.paragraphPosition(paragraph);
						expect(
							Math.abs(after.offset - before.offset),
							JSON.stringify({ before, after }),
						).toBeLessThan(1);
					}

					await review.scrollToEnd();

					expect(await review.tail("Reply 5")).toEqual({
						latestReply: true,
						composer: true,
						scrollable,
					});

					if (scrollable) {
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
					} else {
						await review.collapseEarlierRepliesFromKeyboard();

						expect(await review.earlierRepliesToggleHasFocus()).toBe(true);
						expect(await review.tail("Reply 5")).toEqual({
							latestReply: true,
							composer: true,
							scrollable: false,
						});
					}
				},
			);
		},
	);
});
