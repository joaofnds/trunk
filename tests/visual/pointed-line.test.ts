import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const FILE = "src/sample.ts";
const FIRST = "const first = 1;";
const LAST = "const last = 9;";
const before = `${FIRST}\nconst second = 2;\nconst previous = 3;\nconst fourth = 4;\n${LAST}\n`;
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: before },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: FILE,
			content: before.replace("previous", "current"),
		},
	],
};

describe("the line the pointer leaves the code from", () => {
	const suite = new SuiteHarness();
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for(["inline", "split", "file"] as const)(
		"keeps the author's name on the last line of a %s diff after a flick to the space below",
		async (view, context) => {
			const line = await harness.readDiffText(
				EDITED,
				FILE,
				view,
				context,
				(diff) => diff.flickOut(FIRST, "below"),
			);

			expect(line).toBe(LAST);
		},
	);

	test.for(["inline", "split", "file"] as const)(
		"keeps the author's name on the first line of a %s diff after a flick out of the pane above",
		async (view, context) => {
			const line = await harness.readDiffText(
				EDITED,
				FILE,
				view,
				context,
				(diff) => diff.flickOut(LAST, "above"),
			);

			expect(line).toBe(FIRST);
		},
	);
});
