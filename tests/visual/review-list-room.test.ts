import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { isCutShort, widthOf } from "./measure-element.js";
import { narrowReviewList } from "./review-list-driver.js";

const NARROWEST_LIST = 200;
const UNBROKEN = "extract_the_review_storage_behind_one_boundary";

describe("the review list at its narrowest", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("keeps its New button and a review's state and count whole", (context) =>
		harness.open(context, narrowReviewList("Pagination"), async (reviews) => {
			const controls = await reviews.controls();

			expect(await widthOf(reviews.list)).toBe(NARROWEST_LIST);
			expect(controls).toEqual([
				{ name: "New review", whole: true },
				{ name: "Open", whole: true },
				{ name: "1/1", whole: true },
			]);
		}));

	test("sets a title level with the radio before it and the button after it", (context) =>
		harness.open(context, narrowReviewList("Pagination"), async (reviews) => {
			const { title, radio, menu } = await reviews.titleLine();

			expect(Math.abs(title - radio)).toBeLessThanOrEqual(1);
			expect(Math.abs(title - menu)).toBeLessThanOrEqual(1);
		}));

	test("breaks a title that has no spaces", (context) =>
		harness.open(context, narrowReviewList(UNBROKEN), async (reviews) => {
			expect(await isCutShort(reviews.title)).toBe(false);
		}));

	test("keeps the question before a delete and its answers whole", (context) =>
		harness.open(context, narrowReviewList(UNBROKEN), async (reviews) => {
			await reviews.askToDelete();

			expect(await isCutShort(reviews.question)).toBe(false);
			expect(await reviews.answers()).toEqual([
				{ name: "Cancel", whole: true },
				{ name: "Delete Review", whole: true },
			]);
		}));
});
