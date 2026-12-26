import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { findInDiff, searchCommits } from "./find-bar-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { extentOf } from "./measure-element.js";

describe("the find bar over what it searches", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("moves off a match it would cover", (context) =>
		harness.open(context, findInDiff, async (finder) => {
			await finder.open();
			const opened = await extentOf(finder.bar);

			await finder.find("needle");

			const match = await extentOf(finder.match);
			expect(match.top).toBeLessThan(opened.bottom);
			expect(await finder.coversTheMatch()).toBe(false);
		}));

	test("leaves the commits where they were", (context) =>
		harness.open(context, searchCommits, async (finder) => {
			const before = await extentOf(finder.commit);

			await finder.open();

			expect(await extentOf(finder.commit)).toEqual(before);
		}));
});
