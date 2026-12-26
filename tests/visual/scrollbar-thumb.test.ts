import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { scrollingDiff } from "./scrollbar-thumb-driver.js";

const FILE = "long.txt";
const LONG_BOTH_WAYS = `${"0123456789".repeat(100)}\n`.repeat(100);

const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "one\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: LONG_BOTH_WAYS },
	],
};

describe("the thumb over a scrolling pane", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for(["vertical", "horizontal"] as const)(
		"lies %s over the pane as a sliver a press can take, and takes no room from it",
		async (axis, context) => {
			const { thumb, color } = await harness.open(
				context,
				scrollingDiff(EDITED, FILE),
				async (pane) => ({
					thumb: await pane.thumbWhileScrolling(axis),
					color: await pane.thumbColor(),
				}),
			);

			expect(thumb).toEqual({
				thickness: 5,
				fromEdge: 3,
				takesPress: true,
				color,
				roomTaken: 0,
			});
		},
	);

	test("is the only scrollbar drawn, since the platform's own is hidden", async (context) => {
		const display = await harness.open(
			context,
			scrollingDiff(EDITED, FILE),
			(pane) => pane.nativeScrollbar(),
		);

		expect(display).toBe("none");
	});
});
