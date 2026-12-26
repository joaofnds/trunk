import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { SelectableDiff } from "../../__tests__/helpers/diff/selectable-diff.svelte.js";
import { LineSelection, linesBetween } from "./line-selection.svelte.js";

const BEFORE = 0;
const REMOVED = 1;
const ADDED = 2;
const ALSO_ADDED = 3;
const AFTER = 4;

const LINES = [
	unchanged("before", 1),
	removed("old", 2),
	added("new", 2),
	added("newer", 3),
	unchanged("after", 3, 4),
];

const FILE = changedFile([
	hunkWith("@@ -1,3 +1,4 @@", LINES),
	hunkWith("@@ -9 +10,2 @@", [unchanged("later", 9, 10), added("last", 11)]),
]);

describe(LineSelection, () => {
	let diff: SelectableDiff;

	beforeEach(() => {
		diff = new SelectableDiff(FILE);
	});

	afterEach(() => diff.dispose());

	it("starts empty", () => {
		expect(diff.lines).toEqual([]);
		expect(diff.selection.hunk).toBeNull();
	});

	describe("a click", () => {
		it("selects its line", async () => {
			await diff.click(ADDED);

			expect(diff.lines).toEqual([ADDED]);
			expect(diff.selection.hunk).toEqual({ hunkIndex: 0 });
		});

		it("adds its line to the ones selected in the hunk", async () => {
			await diff.click(REMOVED);
			await diff.click(ALSO_ADDED);

			expect(diff.lines).toEqual([REMOVED, ALSO_ADDED]);
		});

		it("deselects a selected line", async () => {
			await diff.click(REMOVED);
			await diff.click(ADDED);

			await diff.click(REMOVED);

			expect(diff.lines).toEqual([ADDED]);
		});

		it("drops the lines selected in another hunk", async () => {
			await diff.click(ADDED);

			await diff.click(1, { hunk: 1 });

			expect(diff.lines).toEqual([1]);
			expect(diff.selection.hunk).toEqual({ hunkIndex: 1 });
		});

		it("leaves a line that takes no selection alone", async () => {
			diff.selects = ({ origin }) => origin !== "Context";

			await diff.click(BEFORE);

			expect(diff.selection.hunk).toBeNull();
		});
	});

	describe("a shift-click", () => {
		it("selects from the last line clicked down to its own", async () => {
			await diff.click(REMOVED);
			await diff.click(ALSO_ADDED, { shift: true });

			expect(diff.lines).toEqual([REMOVED, ADDED, ALSO_ADDED]);
		});

		it("selects from the last line clicked up to its own", async () => {
			await diff.click(ALSO_ADDED);
			await diff.click(REMOVED, { shift: true });

			expect(diff.lines).toEqual([REMOVED, ADDED, ALSO_ADDED]);
		});

		it("leaves the next one measuring from the same line", async () => {
			await diff.click(ADDED);
			await diff.click(ALSO_ADDED, { shift: true });

			expect(diff.selection.anchor).toBe(ADDED);
		});

		it("measures from the line a drag started on", async () => {
			await diff.drag(ADDED, ALSO_ADDED);

			await diff.click(BEFORE, { shift: true });

			expect(diff.lines).toEqual([BEFORE, REMOVED, ADDED, ALSO_ADDED]);
		});

		it("skips the lines that take no selection", async () => {
			diff.selects = ({ origin }) => origin !== "Delete";
			await diff.click(BEFORE);

			await diff.click(ADDED, { shift: true });

			expect(diff.lines).toEqual([BEFORE, ADDED]);
		});

		it("selects its line alone when nothing was selected in its hunk", async () => {
			await diff.click(ADDED);

			await diff.click(1, { hunk: 1, shift: true });

			expect(diff.lines).toEqual([1]);
		});
	});

	describe("a drag", () => {
		it("selects the lines it crosses", async () => {
			await diff.drag(REMOVED, ALSO_ADDED);

			expect(diff.lines).toEqual([REMOVED, ADDED, ALSO_ADDED]);
		});

		it("gives back the lines it retreats over", async () => {
			await diff.press(REMOVED);
			await diff.cross(ALSO_ADDED);

			await diff.cross(ADDED);

			expect(diff.lines).toEqual([REMOVED, ADDED]);
		});

		it("deselects the lines it crosses when it starts on a selected one", async () => {
			await diff.drag(REMOVED, ALSO_ADDED);

			await diff.drag(ADDED, ALSO_ADDED);

			expect(diff.lines).toEqual([REMOVED]);
		});

		it("stays in the hunk it started in", async () => {
			await diff.press(ALSO_ADDED);

			await diff.cross(1, { hunk: 1 });

			expect(diff.lines).toEqual([ALSO_ADDED]);
		});

		it("stays in the file it started in", async () => {
			await diff.press(REMOVED);
			diff.reload({ ...FILE, path: "src/other.ts" });

			await diff.cross(ALSO_ADDED);

			expect(diff.lines).toEqual([]);
		});

		it("outlives a move that reports no button", async () => {
			await diff.press(REMOVED);

			await diff.cross(ALSO_ADDED, { buttons: 0 });
			expect(diff.lines).toEqual([REMOVED]);
			await diff.cross(ADDED);

			expect(diff.lines).toEqual([REMOVED, ADDED]);
		});

		it("ends with the press", async () => {
			await diff.click(REMOVED);

			await diff.cross(ALSO_ADDED);

			expect(diff.lines).toEqual([REMOVED]);
		});

		it("ends when the diff goes away", async () => {
			await diff.press(REMOVED);
			await diff.dispose();

			await diff.cross(ALSO_ADDED);

			expect(diff.selection.held).toBe(false);
			expect(diff.lines).toEqual([REMOVED]);
		});
	});

	describe("a drag beside split sides", () => {
		beforeEach(() => {
			diff.split = true;
		});

		it("takes the removed and unchanged lines from the old side", async () => {
			await diff.drag(REMOVED, AFTER);

			expect(diff.lines).toEqual([REMOVED, AFTER]);
		});

		it("takes the added and unchanged lines from the new side", async () => {
			await diff.drag(ADDED, BEFORE);

			expect(diff.lines).toEqual([BEFORE, ADDED]);
		});
	});

	describe("the keyboard", () => {
		it("selects a line", async () => {
			await diff.toggle(ADDED);

			expect(diff.lines).toEqual([ADDED]);
		});

		it("deselects a selected line", async () => {
			await diff.toggle(ADDED);
			await diff.toggle(ALSO_ADDED);

			await diff.toggle(ADDED);

			expect(diff.lines).toEqual([ALSO_ADDED]);
		});

		it("selects up to a line with Shift", async () => {
			await diff.toggle(REMOVED);
			await diff.toggle(ALSO_ADDED, { shift: true });

			expect(diff.lines).toEqual([REMOVED, ADDED, ALSO_ADDED]);
		});

		it("leaves the next Shift measuring from the same line", async () => {
			await diff.toggle(ADDED);
			await diff.toggle(ALSO_ADDED, { shift: true });

			expect(diff.selection.anchor).toBe(ADDED);
		});

		it("holds no press", async () => {
			await diff.toggle(ADDED);

			expect(diff.selection.held).toBe(false);
		});
	});

	describe("while a comment is being written", () => {
		beforeEach(async () => {
			await diff.click(REMOVED);
			diff.commenting = true;
		});

		it("selects a line once the comment closes", async () => {
			await diff.click(ADDED);

			expect(diff.lines).toEqual([REMOVED, ADDED]);
		});

		it("keeps the selection when the user keeps the comment", async () => {
			diff.leavesComment = async () => false;

			await diff.click(ADDED);
			await diff.toggle(ADDED);

			expect(diff.lines).toEqual([REMOVED]);
		});

		it("leaves a shift-press to a comment that stretches", async () => {
			diff.stretches = true;

			await diff.click(ADDED, { shift: true });
			await diff.toggle(ADDED, { shift: true });

			expect(diff.lines).toEqual([REMOVED]);
		});

		it.each(["press", "toggle"] as const)(
			"selects nothing by a %s in a file that replaced its own before the comment closed",
			async (gesture) => {
				const closing = Promise.withResolvers<boolean>();
				diff.leavesComment = () => closing.promise;
				const done = diff[gesture](ADDED);
				diff.reload({ ...FILE, path: "src/other.ts" });

				closing.resolve(true);
				await done;

				expect(diff.lines).toEqual([]);
			},
		);

		it("drags nothing when the press ends before the comment closes", async () => {
			const closing = Promise.withResolvers<boolean>();
			diff.leavesComment = () => closing.promise;
			const pressed = diff.press(ADDED);
			await diff.release();
			closing.resolve(true);
			await pressed;

			await diff.cross(AFTER);

			expect(diff.lines).toEqual([REMOVED, ADDED]);
		});
	});

	describe("when unchanged lines above the hunk come into view", () => {
		beforeEach(() => diff.drag(REMOVED, ADDED));

		it("follows the lines it selected", () => {
			diff.selection.shift({ hunkIndex: 0 }, 10);

			expect(diff.lines).toEqual([REMOVED + 10, ADDED + 10]);
			expect(diff.selection.anchor).toBe(REMOVED + 10);
		});

		it("drops the lines that go out of view again", () => {
			diff.selection.shift({ hunkIndex: 0 }, -ADDED);

			expect(diff.lines).toEqual([0]);
			expect(diff.selection.anchor).toBeNull();
		});

		it("stays put when they are above another hunk", () => {
			diff.selection.shift({ hunkIndex: 1 }, 10);

			expect(diff.lines).toEqual([REMOVED, ADDED]);
		});
	});

	it("counts only its changed lines as changes", async () => {
		await diff.drag(BEFORE, ADDED);

		expect(diff.selection.changes).toEqual([REMOVED, ADDED]);
	});

	it("is dropped when the diff loads again", async () => {
		await diff.click(ADDED);

		diff.reload(changedFile([hunkWith("@@ -1 +1 @@", [LINES[0]])]));

		expect(diff.lines).toEqual([]);
		expect(diff.selection.shown).toBeNull();
	});

	it("drops its lines and the press that holds them when cleared", async () => {
		await diff.press(REMOVED);
		diff.selection.clear();

		await diff.cross(ADDED);

		expect(diff.lines).toEqual([]);
		expect(diff.selection.held).toBe(false);
	});
});

describe(linesBetween, () => {
	it("takes the lines in either order", () => {
		const down = linesBetween(REMOVED, ALSO_ADDED, LINES, () => true);
		const up = linesBetween(ALSO_ADDED, REMOVED, LINES, () => true);

		expect(down).toEqual(new Set([REMOVED, ADDED, ALSO_ADDED]));
		expect(up).toEqual(down);
	});

	it("leaves out the lines that are not taken", () => {
		const between = linesBetween(
			BEFORE,
			AFTER,
			LINES,
			({ origin }) => origin === "Add",
		);

		expect(between).toEqual(new Set([ADDED, ALSO_ADDED]));
	});
});
