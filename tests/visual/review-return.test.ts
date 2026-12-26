import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { linkedReview } from "./review-panel-driver.js";

const FILE = "review.txt";
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "before\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "after\n" },
	],
};

describe("returning to the review", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test("keeps the panel scrolled where a commit link was followed", async (context) => {
		await harness.open(
			context,
			linkedReview(EDITED, FILE, 40),
			async (panel) => {
				const left = await panel.scrollToReply(20);

				await panel.followCommitIn(20);
				await panel.goBack();

				expect(left).toBeGreaterThan(0);
				expect(await panel.scrollTop()).toBe(left);
			},
		);
	});
});
