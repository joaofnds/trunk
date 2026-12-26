import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { commitNote } from "./commit-note-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { widthOf } from "./measure-element.js";

const NARROWEST_PANE = 200;
const LONG_TITLE = "Move the review storage behind one boundary";

describe("a note begun on a commit in the narrowest detail pane", () => {
	const suite = new SuiteHarness(process.stderr);
	let harness: VisualHarness;

	beforeAll(async () => {
		harness = await suite.start({ cases: [], pages: 1 });
	});
	afterAll(() => suite.teardown());

	test("keeps every action whole", (context) =>
		harness.open(
			context,
			commitNote(NARROWEST_PANE, LONG_TITLE),
			async (note) => {
				const actions = await note.actions();

				expect(await widthOf(note.notes)).toBe(NARROWEST_PANE);
				expect(actions).toEqual([
					{ name: "Preview", whole: true },
					{ name: "Cancel", whole: true },
					{ name: "Start a batch", whole: true },
					{ name: "Add note", whole: true },
				]);
			},
		));

	test("spells out the cut title of the review it lands in", (context) =>
		harness.open(
			context,
			commitNote(NARROWEST_PANE, LONG_TITLE),
			async (note) => {
				expect(await note.pointAtTitle()).toBe(LONG_TITLE);
			},
		));
});
