import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { cutMessage, quotedCode } from "./cut-text-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

const STILL = { x: 0, y: 0 };

describe("text cut at the edge of its box, with a selection extended past the cut", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test.for([
		{ kind: "a short", line: "opening words, last word" },
		{ kind: "an overlong", line: `opening ${"words, ".repeat(60)}last word` },
	])("keeps $kind quoted line of code in place", async ({ line }, context) => {
		await harness.open(context, quotedCode(line), async (code) => {
			const extended = await code.extendSelection([
				"Shift+End",
				"Shift+ArrowRight",
			]);

			expect(extended.selected).toContain(`${line}\n`);
			expect(extended.slid).toEqual(STILL);
		});
	});

	test("keeps a commit message at its first line", async (context) => {
		await harness.open(context, cutMessage, async (message) => {
			const extended = await message.extendSelection(
				Array.from({ length: 21 }, () => "Shift+ArrowDown"),
			);

			expect(extended.selected).toContain("Line 20.");
			expect(extended.slid).toEqual(STILL);
		});
	});
});
