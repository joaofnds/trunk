import { afterAll, beforeAll, describe, expect, test } from "vitest";
import {
	hyphenatedFolder,
	LONGEST,
	lengtheningNames,
} from "./file-folders-driver.js";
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

	test("goes away a whole folder at a time, and loses letters only once one is left", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const drawn = await folders.folders();

			expect(Array.from(new Set(drawn))).toEqual([
				"src/components/review",
				"…/components/review",
				"…/review",
				"|…/review",
				"",
			]);
		}));

	test("stays as it is while the pointer brings a button into its row", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const atRest = await folders.folders();

			const underPointer = await folders.foldersUnderPointer();

			expect(underPointer).toEqual(atRest);
		}));

	test.for([
		{ kind: "a plain folder", scene: lengtheningNames },
		{ kind: "a folder with hyphens", scene: hyphenatedFolder },
	])(
		"shows $kind whole in the header of a diff with room to spare",
		({ scene }, context) =>
			harness.open(context, scene(), async (folders) => {
				const folder = await folders.inDiffHeader(0);

				expect(folder.shown).toBeGreaterThanOrEqual(folder.whole);
			}),
	);

	test("comes back whole in the header of a diff that grows", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const drawn = await folders.inDiffHeaderAsItGrows(LONGEST.row);

			expect(drawn).toEqual(["…/review", "src/components/review"]);
		}));

	test("is spelled out by a tooltip where the row leaves it out", (context) =>
		harness.open(context, lengtheningNames(), async (folders) => {
			const tooltip = await folders.tooltipOver(LONGEST.row);

			expect(tooltip).toBe(LONGEST.path);
		}));
});
