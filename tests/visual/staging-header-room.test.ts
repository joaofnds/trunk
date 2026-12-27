import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { isCutShort } from "./measure-element.js";
import { headerOnNoBranch } from "./staging-header-driver.js";

describe("the staging panel's header at the width it opens to", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("says no branch in full beside a tree's controls", (context) =>
		harness.open(context, headerOnNoBranch(), async (branch) => {
			expect(await isCutShort(branch)).toBe(false);
		}));
});
