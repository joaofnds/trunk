import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import {
	openingDocument,
	openingFile,
	openingHistory,
	openingRepository,
	openingSettings,
} from "./loading-message-driver.js";

const FILE = "notes.md";
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "before\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "after\n" },
	],
};

describe("what a pane shows while it loads", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});

	afterAll(() => suite.teardown());

	test.for([
		{ of: "a file", scene: openingFile(EDITED, FILE, "no-preference") },
		{
			of: "a file with motion reduced",
			scene: openingFile(EDITED, FILE, "reduce"),
		},
		{ of: "a rendered document", scene: openingDocument(EDITED, FILE) },
		{ of: "a file's history", scene: openingHistory(EDITED, FILE) },
		{ of: "a repository's commits", scene: openingRepository(EDITED) },
		{ of: "how sharing stands", scene: openingSettings(EDITED) },
	])(
		"comes into sight only once the wait for $of is long",
		async ({ scene }, context) => {
			const opacity = await harness.open(context, scene, async (loading) => {
				const early = await loading.opacityAfter(499);
				const late = await loading.opacityAfter(700);
				await loading.finishLoading();

				return { early, late };
			});

			expect(opacity).toEqual({ early: 0, late: 1 });
		},
	);
});
