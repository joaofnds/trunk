import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { longNamedDiff } from "./file-names-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

describe("a file's name in the header of a diff", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for([
		["filename-first", "ConversationParticipantsWithUnreadRepliesList.svelte"],
		["full-path", "src/ConversationParticipantsWithUnreadRepliesList.svelte"],
	] as const)(
		"is cut in its middle, and comes back whole as the diff grows, in the %s style",
		([style, shown], context) =>
			harness.open(context, longNamedDiff(style), async (names) => {
				const { cut, whole } = await names.asItGrows();

				expect(cut).toMatch(/^Convers\w*…\w*\.svelte$/);
				expect(whole).toBe(shown);
			}),
	);
});
