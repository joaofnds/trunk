import { describe, expect, it } from "vitest";
import type { EntryThere } from "../command-replies.js";
import type { FieldPath } from "./recent-picker-folder.js";
import type { PickerChoice } from "./recent-picker-items.js";
import {
	clampHighlightedIdx,
	folderKeys,
	nextHighlightedIdx,
	type PickerKeyContext,
	pickerKeyAction,
} from "./recent-picker-keys.js";

/** The keys' context for `key`, with no modifier and no input method composing. */
function keyed(
	key: string,
	queryEmpty: boolean,
	held: Partial<PickerKeyContext> = {},
): PickerKeyContext {
	return {
		key,
		queryEmpty,
		composing: false,
		command: false,
		shift: false,
		completes: false,
		...held,
	};
}

describe("pickerKeyAction", () => {
	it("maps ArrowDown to highlight-down and prevents default", () => {
		expect(pickerKeyAction(keyed("ArrowDown", false))).toEqual({
			action: { kind: "highlight-down" },
			preventDefault: true,
		});
	});

	it("maps ArrowUp to highlight-up and prevents default", () => {
		expect(pickerKeyAction(keyed("ArrowUp", false))).toEqual({
			action: { kind: "highlight-up" },
			preventDefault: true,
		});
	});

	it("maps Enter to pick and prevents default", () => {
		expect(pickerKeyAction(keyed("Enter", false))).toEqual({
			action: { kind: "pick" },
			preventDefault: true,
		});
	});

	it("maps Escape to close and prevents default", () => {
		expect(pickerKeyAction(keyed("Escape", false))).toEqual({
			action: { kind: "close" },
			preventDefault: true,
		});
	});

	it("maps Backspace on an empty query to back without preventing default", () => {
		// The browser's default for Backspace on an empty input is a no-op, so
		// the picker goes back but lets the event proceed normally.
		expect(pickerKeyAction(keyed("Backspace", true))).toEqual({
			action: { kind: "back" },
			preventDefault: false,
		});
	});

	it("ignores Backspace when the query is not empty (browser deletes the char)", () => {
		expect(pickerKeyAction(keyed("Backspace", false))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});

	it("ignores any other key", () => {
		expect(pickerKeyAction(keyed("a", false))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
		expect(pickerKeyAction(keyed("Tab", true))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});
});

describe("pickerKeyAction while an input method composes", () => {
	it.each(["Enter", "ArrowDown", "ArrowUp", "Escape", "Backspace"])(
		"leaves %s to the input method",
		(key) => {
			expect(pickerKeyAction(keyed(key, true, { composing: true }))).toEqual({
				action: { kind: "ignore" },
				preventDefault: false,
			});
		},
	);
});

describe("pickerKeyAction for the keys that browse a Mac's folders", () => {
	it("completes the highlighted subfolder on Tab, keeping the focus in the field", () => {
		expect(pickerKeyAction(keyed("Tab", false, { completes: true }))).toEqual({
			action: { kind: "complete" },
			preventDefault: true,
		});
	});

	it.each([
		["with nothing to complete", { completes: false }],
		["with Shift", { completes: true, shift: true }],
	])("leaves Tab to move the focus %s", (_, held) => {
		expect(pickerKeyAction(keyed("Tab", false, held))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});

	it("leaves ArrowRight to the caret", () => {
		expect(pickerKeyAction(keyed("ArrowRight", true))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});

	it.each([
		["the period", "."],
		["what Shift makes of the period", ">"],
	])("toggles the hidden folders on Command-Shift and %s", (_, key) => {
		expect(
			pickerKeyAction(keyed(key, false, { command: true, shift: true })),
		).toEqual({ action: { kind: "toggle-hidden" }, preventDefault: true });
	});

	it.each([
		["Command alone", { command: true, shift: false }],
		["Shift alone", { command: false, shift: true }],
	])("types the period with %s", (_, modifiers) => {
		expect(pickerKeyAction(keyed(".", false, modifiers))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});
});

describe("folderKeys", () => {
	const inCode = { folder: "~/code", filter: "" };
	const notes: EntryThere = {
		name: "tailnet://m5p/Users/ada/code/notes",
		path: "/Users/ada/code/notes",
		repository: false,
		hidden: false,
		modified: 0,
	};

	it("names each key a subfolder answers to", () => {
		expect(
			folderKeys({ kind: "entry", entry: notes, marks: [] }, inCode),
		).toEqual([
			[["↑", "↓"], "move"],
			[["↵"], "enter folder"],
			[["⇥"], "complete"],
			[["⌫"], "up"],
			[["⌘", "⇧", "."], "hidden folders"],
			[["esc"], "close"],
		]);
	});

	it.each<[string, string, PickerChoice]>([
		[
			"open",
			"a repository",
			{ kind: "entry", entry: { ...notes, repository: true }, marks: [] },
		],
		[
			"open",
			"the folder listed, a repository",
			{ kind: "here", name: "tailnet://m5p/Users/ada/code" },
		],
		["up", "the way up", { kind: "up", path: "/Users/ada" }],
	])("names Return %j on %s", (meaning, _, item) => {
		expect(folderKeys(item, inCode)).toContainEqual([["↵"], meaning]);
	});

	it.each<[string, PickerChoice | undefined]>([
		["the way up", { kind: "up", path: "/Users/ada" }],
		[
			"the folder listed",
			{ kind: "here", name: "tailnet://m5p/Users/ada/code" },
		],
		["nothing", undefined],
	])("offers no completion on %s", (_, item) => {
		expect(folderKeys(item, inCode).map(([, m]) => m)).not.toContain(
			"complete",
		);
	});

	it("leaves Return out where nothing is highlighted", () => {
		expect(
			folderKeys(undefined, inCode).map(([keys]) => keys),
		).not.toContainEqual(["↵"]);
	});

	it.each<[string, FieldPath | null]>([
		["a filter", { folder: "~/code", filter: "no" }],
		["home", { folder: "~", filter: "" }],
		["the root", { folder: "/", filter: "" }],
		["no path", null],
	])("leaves Backspace out where it deletes no folder, with %s", (_, field) => {
		expect(folderKeys(undefined, field).map(([, m]) => m)).not.toContain("up");
	});
});

describe("nextHighlightedIdx", () => {
	it("moves down one step within bounds", () => {
		expect(nextHighlightedIdx("down", { current: 0, length: 5 })).toBe(1);
		expect(nextHighlightedIdx("down", { current: 2, length: 5 })).toBe(3);
	});

	it("clamps down at the last index", () => {
		expect(nextHighlightedIdx("down", { current: 4, length: 5 })).toBe(4);
	});

	it("moves up one step within bounds", () => {
		expect(nextHighlightedIdx("up", { current: 3, length: 5 })).toBe(2);
		expect(nextHighlightedIdx("up", { current: 1, length: 5 })).toBe(0);
	});

	it("clamps up at zero", () => {
		expect(nextHighlightedIdx("up", { current: 0, length: 5 })).toBe(0);
	});

	it("returns zero when the list is empty (no rows to land on)", () => {
		expect(nextHighlightedIdx("down", { current: 0, length: 0 })).toBe(0);
		expect(nextHighlightedIdx("up", { current: 0, length: 0 })).toBe(0);
	});
});

describe("clampHighlightedIdx", () => {
	it("returns the index unchanged when in bounds", () => {
		expect(clampHighlightedIdx(2, { length: 5 })).toBe(2);
		expect(clampHighlightedIdx(0, { length: 5 })).toBe(0);
		expect(clampHighlightedIdx(4, { length: 5 })).toBe(4);
	});

	it("clamps to the last index when the list shrank below the current highlight", () => {
		expect(clampHighlightedIdx(5, { length: 3 })).toBe(2);
		expect(clampHighlightedIdx(100, { length: 1 })).toBe(0);
	});

	it("returns zero when the list is empty", () => {
		expect(clampHighlightedIdx(3, { length: 0 })).toBe(0);
		expect(clampHighlightedIdx(0, { length: 0 })).toBe(0);
	});
});
