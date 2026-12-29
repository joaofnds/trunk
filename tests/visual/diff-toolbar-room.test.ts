import { afterAll, beforeAll, expect, test } from "vitest";
import { narrowDiffToolbar } from "./diff-toolbar-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { widthOf } from "./measure-element.js";

const NARROWEST_CENTER = 400;

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

test.for([
	{ from: "unstaged files", action: "Stage file" },
	{ from: "staged files", action: "Unstage file" },
	{ from: "a commit", action: "Comment file" },
] as const)(
	"keeps the file's name and every button of a diff from $from whole in the narrowest center pane",
	({ from, action }, context) =>
		harness.open(context, narrowDiffToolbar(from), async (diff) => {
			const buttons = await diff.buttons();
			const width = await widthOf(diff.toolbar);

			expect(width - NARROWEST_CENTER).toBeGreaterThanOrEqual(0);
			expect(width - NARROWEST_CENTER).toBeLessThan(2);
			expect(await diff.fileName()).toBe("getting-started.md");
			expect(buttons).toEqual(
				buttons.map(({ name }) => ({ name, whole: true })),
			);
			expect(buttons.map(({ name }) => name)).toEqual(
				expect.arrayContaining([action, "Next hunk", "Close diff"]),
			);
		}),
);

test("sets every button of a diff on the two lines of the narrowest toolbar", (context) =>
	harness.open(context, narrowDiffToolbar("a commit"), async (diff) => {
		expect(await diff.buttonLines()).toHaveLength(2);
	}));

test("keeps the file's name in place when the file gets a comment", (context) =>
	harness.open(context, narrowDiffToolbar("a commit"), async (diff) => {
		const { uncommented, commented } = await diff.nameOnceCommented();

		expect(commented.y).toBe(uncommented.y);
	}));
