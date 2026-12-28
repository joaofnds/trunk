import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { LONGEST, lengtheningNames } from "./file-folders-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";

/** The ellipsis and the last few letters of a folder. */
const READABLE = 30;

describe("the folder beside a file's name", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("shows its end or nothing, and never a lone ellipsis", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const widths = await folders.widths();

			const shown = widths.filter((width) => width > 0);
			expect(Math.min(...shown)).toBeGreaterThanOrEqual(READABLE);
			expect(shown.length).toBeLessThan(widths.length);
		}));

	test("shows whole in the header of a diff with room to spare", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const folder = await folders.inDiffHeader(0);

			expect(folder.shown).toBeGreaterThanOrEqual(folder.whole);
		}));

	test("is spelled out by a tooltip where the row leaves it out", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const tooltip = await folders.tooltipOver(LONGEST.row);

			expect(tooltip).toBe(LONGEST.path);
		}));
});
