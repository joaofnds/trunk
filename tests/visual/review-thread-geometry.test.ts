import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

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

describe.concurrent("inline review history", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 2 });
	});

	afterAll(() => suite.teardown());

	test("joins the line range directly to the comment in both layouts", async (context) => {
		const shortRange: RepoSpec = {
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

		await harness.readInlineReview(
			shortRange,
			FILE,
			[],
			context,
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

	test("returns keyboard focus to the comment after jumping to the start of its range", async (context) => {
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

		await harness.readInlineReview(
			longRange,
			FILE,
			[],
			context,
			async (review) => {
				await review.followRange();

				await expect.poll(() => review.rangeReturnHasFocus()).toBe(true);
				await review.returnToRangeCard();
				await expect.poll(() => review.rangeCardHasFocus()).toBe(true);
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

			await harness.readInlineReview(
				EDITED,
				FILE,
				[oldest, "Reply 2", "Reply 3", "Reply 4", "Reply 5"],
				context,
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
