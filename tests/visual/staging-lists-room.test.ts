import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf } from "./measure-element.js";
import { fortyChanged } from "./staging-lists-driver.js";

const ROW = 28;

describe("the staging panel's lists with more changes than fit", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("give an empty staged list no more than its header and two rows", (context) =>
		harness.open(context, fortyChanged(), async (lists) => {
			const staged = await extentOf(lists.staged);

			expect(staged.height).toBeLessThanOrEqual(3 * ROW + 1);
		}));

	test("take their heights again after the review page covered them", (context) =>
		harness.open(context, fortyChanged(), async (lists) => {
			const before = await extentOf(lists.unstaged);

			await lists.visitReviews();

			expect(await extentOf(lists.unstaged)).toEqual(before);
		}));

	test("keep a row under the pointer that staged the last one in sight", (context) =>
		harness.open(context, fortyChanged(), async (lists) => {
			await lists.stageLastThree();

			const pressed = await lists.stageLastRowInSight();
			await lists.untilStaged(4);

			const unstaged = await extentOf(lists.unstaged);

			expect(unstaged.bottom).toBeGreaterThan(pressed.y);
		}));

	test("show every staged file once the pointer has left", (context) =>
		harness.open(context, fortyChanged(), async (lists) => {
			await lists.stageLastThree();
			await lists.stageLastRowInSight();
			await lists.untilStaged(4);

			await lists.leave();

			const staged = await extentOf(lists.staged);
			expect(staged.height).toBeGreaterThanOrEqual(5 * ROW);
		}));
});
