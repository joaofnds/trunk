import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { headingsInHalfAScreen } from "./section-headings-driver.js";

describe("section headings in half a screen", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("keep the branches' buttons beside their title", (context) =>
		harness.open(context, headingsInHalfAScreen, async (headings) => {
			expect(await headings.actionIsBelowTitle(headings.branches)).toBe(false);
		}));

	test("keep the unstaged files' buttons beside their title", (context) =>
		harness.open(context, headingsInHalfAScreen, async (headings) => {
			expect(await headings.actionIsBelowTitle(headings.unstaged)).toBe(false);
		}));
});
