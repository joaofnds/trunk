import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { commitBars, workingTreeBars } from "./pane-bars-driver.js";

const WORDS_INSET = 12;
const CONTROLS_INSET = 8;

describe("the bars of the detail pane", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 2 });
	});
	afterAll(() => suite.teardown());

	test("start their words and end their controls on one line in the working tree", (context) =>
		harness.open(context, workingTreeBars(), async (bars) => {
			expect(await bars.insetOf("1 file changed")).toBeCloseTo(WORDS_INSET);
			expect(await bars.roomAfterSwitch("Tree view")).toBe(CONTROLS_INSET);
			expect(await bars.roomAfter("Stage all changes")).toBe(CONTROLS_INSET);
		}));

	test("start their words and end their controls on the same lines in a commit", (context) =>
		harness.open(context, commitBars(), async (bars) => {
			expect(await bars.insetOf("Notes")).toBeCloseTo(WORDS_INSET);
			expect(await bars.insetOf("1 file changed")).toBeCloseTo(WORDS_INSET);
			expect(await bars.roomAfter("Close commit detail")).toBe(CONTROLS_INSET);
			expect(await bars.roomAfter("Add Note")).toBe(CONTROLS_INSET);
			expect(await bars.roomAfterSwitch("Tree view")).toBe(CONTROLS_INSET);
		}));

	test.for([
		{ view: "the working tree", scene: workingTreeBars() },
		{ view: "a commit", scene: commitBars() },
	])(
		"hold the files of $view still while a filter opens",
		({ scene }, context) =>
			harness.open(context, scene, async (bars) => {
				const top = await bars.topOfFiles();

				await bars.openFilter();

				expect(await bars.topOfFiles()).toBe(top);
			}),
	);
});
