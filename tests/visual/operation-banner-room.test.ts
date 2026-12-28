import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { stoppedMerge, stoppedRebase } from "./operation-banner-driver.js";

const LONG = "feature/nested-module";
const SHORT = "fix";
const ANOTHER = "next";

describe("the branches of an operation stopped partway", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for([
		{ operation: "merged", stopped: stoppedMerge({ on: SHORT, other: LONG }) },
		{
			operation: "rebased",
			stopped: stoppedRebase({ on: LONG, other: SHORT }),
		},
	])(
		"give a branch being $operation a line of its own when both do not fit one",
		({ stopped }, context) =>
			harness.open(context, stopped, async (banner) => {
				expect(await banner.isBranchCut(LONG)).toBe(false);
			}),
	);

	test.for([
		{ operation: "merge", stopped: stoppedMerge },
		{ operation: "rebase", stopped: stoppedRebase },
	])("share one line in a $operation of short names", ({ stopped }, context) =>
		harness.open(
			context,
			stopped({ on: SHORT, other: ANOTHER }),
			async (banner) => {
				expect(await banner.sharesLine(SHORT, ANOTHER)).toBe(true);
			},
		),
	);
});
