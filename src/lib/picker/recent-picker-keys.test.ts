import { describe, expect, it } from "vitest";
import { keyContext } from "../../__tests__/helpers/picker/key-context.js";
import type { EntryThere } from "../command-replies.js";
import type { FieldPath } from "./recent-picker-folder.js";
import type { PickerChoice } from "./recent-picker-items.js";
import {
	clampHighlightedIndex,
	folderShortcuts,
	nextHighlightedIndex,
	pickerKeyAction,
} from "./recent-picker-keys.js";

describe(pickerKeyAction, () => {
	it("maps ArrowDown to highlight-down and prevents default", () => {
		expect(pickerKeyAction(keyContext("ArrowDown", false))).toEqual({
			action: { kind: "highlight-down" },
			preventDefault: true,
		});
	});

	it("maps ArrowUp to highlight-up and prevents default", () => {
		expect(pickerKeyAction(keyContext("ArrowUp", false))).toEqual({
			action: { kind: "highlight-up" },
			preventDefault: true,
		});
	});

	it("maps Enter to pick and prevents default", () => {
		expect(pickerKeyAction(keyContext("Enter", false))).toEqual({
			action: { kind: "pick" },
			preventDefault: true,
		});
	});

	it("maps Escape to close and prevents default", () => {
		expect(pickerKeyAction(keyContext("Escape", false))).toEqual({
			action: { kind: "close" },
			preventDefault: true,
		});
	});

	it("maps Backspace on an empty query to back without preventing default", () => {
		expect(pickerKeyAction(keyContext("Backspace", true))).toEqual({
			action: { kind: "back" },
			preventDefault: false,
		});
	});

	it("ignores Backspace when the query is not empty (browser deletes the char)", () => {
		expect(pickerKeyAction(keyContext("Backspace", false))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});

	it("ignores any other key", () => {
		expect(pickerKeyAction(keyContext("a", false))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
		expect(pickerKeyAction(keyContext("Tab", true))).toEqual({
			action: { kind: "ignore" },
			preventDefault: false,
		});
	});

	describe("for the keys that browse a Mac's folders", () => {
		it("completes the highlighted subfolder on Tab, keeping the focus in the field", () => {
			expect(
				pickerKeyAction(keyContext("Tab", false, { completes: true })),
			).toEqual({
				action: { kind: "complete" },
				preventDefault: true,
			});
		});

		it.each([
			["with nothing to complete", { completes: false }],
			["with Shift", { completes: true, shift: true }],
		])("leaves Tab to move the focus %s", (_, held) => {
			expect(pickerKeyAction(keyContext("Tab", false, held))).toEqual({
				action: { kind: "ignore" },
				preventDefault: false,
			});
		});

		it("leaves ArrowRight to the caret", () => {
			expect(pickerKeyAction(keyContext("ArrowRight", true))).toEqual({
				action: { kind: "ignore" },
				preventDefault: false,
			});
		});

		it.each([
			["the period", "."],
			["what Shift makes of the period", ">"],
		])("toggles the hidden folders on Command-Shift and %s", (_, key) => {
			expect(
				pickerKeyAction(keyContext(key, false, { command: true, shift: true })),
			).toEqual({ action: { kind: "toggle-hidden" }, preventDefault: true });
		});

		it.each([
			["Command alone", { command: true, shift: false }],
			["Shift alone", { command: false, shift: true }],
		])("types the period with %s", (_, modifiers) => {
			expect(pickerKeyAction(keyContext(".", false, modifiers))).toEqual({
				action: { kind: "ignore" },
				preventDefault: false,
			});
		});
	});
});

describe(folderShortcuts, () => {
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
			folderShortcuts({ kind: "entry", entry: notes, marks: [] }, inCode),
		).toEqual([
			{ keys: ["↑", "↓"], action: "Move" },
			{ keys: ["↵"], action: "Enter Folder" },
			{ keys: ["⇥"], action: "Complete" },
			{ keys: ["⌫"], action: "Up" },
			{ keys: ["esc"], action: "Close" },
		]);
	});

	it.each<[string, string, PickerChoice]>([
		[
			"Open",
			"a repository",
			{ kind: "entry", entry: { ...notes, repository: true }, marks: [] },
		],
		[
			"Open",
			"the folder listed, a repository",
			{ kind: "here", name: "tailnet://m5p/Users/ada/code" },
		],
		["Up", "the way up", { kind: "up", path: "/Users/ada" }],
	])("names Return %j on %s", (action, _, item) => {
		expect(folderShortcuts(item, inCode)).toContainEqual({
			keys: ["↵"],
			action,
		});
	});

	it.each<[string, PickerChoice | undefined]>([
		["the way up", { kind: "up", path: "/Users/ada" }],
		[
			"the folder listed",
			{ kind: "here", name: "tailnet://m5p/Users/ada/code" },
		],
		["nothing", undefined],
	])("offers no completion on %s", (_, item) => {
		expect(
			folderShortcuts(item, inCode).map(({ action }) => action),
		).not.toContain("Complete");
	});

	it("names one key for going up on the way up", () => {
		const up: PickerChoice = { kind: "up", path: "/Users/ada" };

		expect(
			folderShortcuts(up, inCode).filter(({ action }) => action === "Up"),
		).toEqual([{ keys: ["↵"], action: "Up" }]);
	});

	it("leaves Return out where nothing is highlighted", () => {
		expect(
			folderShortcuts(undefined, inCode).map(({ keys }) => keys),
		).not.toContainEqual(["↵"]);
	});

	it.each<[string, FieldPath | null]>([
		["a filter", { folder: "~/code", filter: "no" }],
		["home", { folder: "~", filter: "" }],
		["the root", { folder: "/", filter: "" }],
		["no path", null],
	])("leaves Backspace out where it deletes no folder, with %s", (_, field) => {
		expect(
			folderShortcuts(undefined, field).map(({ action }) => action),
		).not.toContain("Up");
	});
});

describe(nextHighlightedIndex, () => {
	it("moves down one step within bounds", () => {
		expect(nextHighlightedIndex("down", { current: 0, length: 5 })).toBe(1);
		expect(nextHighlightedIndex("down", { current: 2, length: 5 })).toBe(3);
	});

	it("clamps down at the last index", () => {
		expect(nextHighlightedIndex("down", { current: 4, length: 5 })).toBe(4);
	});

	it("moves up one step within bounds", () => {
		expect(nextHighlightedIndex("up", { current: 3, length: 5 })).toBe(2);
		expect(nextHighlightedIndex("up", { current: 1, length: 5 })).toBe(0);
	});

	it("clamps up at zero", () => {
		expect(nextHighlightedIndex("up", { current: 0, length: 5 })).toBe(0);
	});

	it("returns zero when the list is empty (no rows to land on)", () => {
		expect(nextHighlightedIndex("down", { current: 0, length: 0 })).toBe(0);
		expect(nextHighlightedIndex("up", { current: 0, length: 0 })).toBe(0);
	});
});

describe(clampHighlightedIndex, () => {
	it("returns the index unchanged when in bounds", () => {
		expect(clampHighlightedIndex(2, { length: 5 })).toBe(2);
		expect(clampHighlightedIndex(0, { length: 5 })).toBe(0);
		expect(clampHighlightedIndex(4, { length: 5 })).toBe(4);
	});

	it("clamps to the last index when the list shrank below the current highlight", () => {
		expect(clampHighlightedIndex(5, { length: 3 })).toBe(2);
		expect(clampHighlightedIndex(100, { length: 1 })).toBe(0);
	});

	it("returns zero when the list is empty", () => {
		expect(clampHighlightedIndex(3, { length: 0 })).toBe(0);
		expect(clampHighlightedIndex(0, { length: 0 })).toBe(0);
	});
});
