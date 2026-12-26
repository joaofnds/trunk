import { describe, expect, it } from "vitest";
import { applyEdit } from "../../__tests__/helpers/review/marked-field.js";
import {
	continueList,
	linkSelection,
	pasteAsLink,
	prefixLines,
	wrapSelection,
} from "./markdown-editing.js";

describe(continueList, () => {
	it.each([
		["- one|", "- one\n- |"],
		["* one|", "* one\n* |"],
		["  - nested|", "  - nested\n  - |"],
		["1. one|", "1. one\n2. |"],
		["9) nine|", "9) nine\n10) |"],
		["- [x] done|", "- [x] done\n- [ ] |"],
	])("continues %j as the next item", (before, after) => {
		expect(applyEdit(continueList, before)).toBe(after);
	});

	it("carries the text after the caret into the new item", () => {
		expect(applyEdit(continueList, "- one| two")).toBe("- one\n- |two");
	});

	it("ends the list on an empty item, leaving the line blank", () => {
		expect(applyEdit(continueList, "- one\n- |")).toBe("- one\n|");
	});

	it("ends a task list on an empty task", () => {
		expect(applyEdit(continueList, "- [ ] |")).toBe("|");
	});

	it("leaves a line that is no list item to the plain newline", () => {
		expect(applyEdit(continueList, "plain|")).toBeNull();
	});

	it("leaves a selection to the plain newline", () => {
		expect(applyEdit(continueList, "- [one]")).toBeNull();
	});

	it("leaves a caret inside the marker to the plain newline", () => {
		expect(applyEdit(continueList, "|- one")).toBeNull();
	});
});

describe(wrapSelection, () => {
	it("wraps the selected text and keeps it selected", () => {
		expect(applyEdit((f) => wrapSelection(f, "**"), "a [bold] word")).toBe(
			"a **[bold]** word",
		);
	});

	it("puts the caret between the marks when nothing is selected", () => {
		expect(applyEdit((f) => wrapSelection(f, "`"), "run |")).toBe("run `|`");
	});

	it("unwraps text the marks already surround", () => {
		expect(applyEdit((f) => wrapSelection(f, "_"), "an _[aside]_")).toBe(
			"an [aside]",
		);
	});
});

describe(linkSelection, () => {
	it("makes the selected text a link and selects the url to type over", () => {
		expect(applyEdit(linkSelection, "see [the docs]")).toBe(
			"see [the docs]([url])",
		);
	});

	it("opens an empty link with the caret in its text", () => {
		expect(applyEdit(linkSelection, "see |")).toBe("see [|](url)");
	});
});

describe(prefixLines, () => {
	it("prefixes every line the selection touches", () => {
		expect(applyEdit((f) => prefixLines(f, "- "), "[one\ntwo]")).toBe(
			"[- one\n- two]",
		);
	});

	it("numbers the lines of an ordered list", () => {
		expect(applyEdit((f) => prefixLines(f, "1. "), "[one\ntwo]")).toBe(
			"[1. one\n2. two]",
		);
	});

	it("quotes the line the caret is on", () => {
		expect(applyEdit((f) => prefixLines(f, "> "), "said |so")).toBe(
			"[> said so]",
		);
	});

	it("removes the prefix when every line already has it", () => {
		expect(applyEdit((f) => prefixLines(f, "> "), "[> one\n> two]")).toBe(
			"[one\ntwo]",
		);
	});
});

describe(pasteAsLink, () => {
	it("links the selected text to a pasted url", () => {
		expect(
			applyEdit((f) => pasteAsLink(f, "https://example.com"), "see [this]"),
		).toBe("see [this](https://example.com)|");
	});

	it("leaves a paste with nothing selected to the plain paste", () => {
		expect(
			applyEdit((f) => pasteAsLink(f, "https://example.com"), "see |"),
		).toBeNull();
	});

	it("leaves pasted text that is no url to the plain paste", () => {
		expect(
			applyEdit((f) => pasteAsLink(f, "some words"), "see [this]"),
		).toBeNull();
	});
});
