import { afterEach, describe, expect, it } from "vitest";
import {
	type CodeSelectionFixture,
	selectCode,
} from "../__tests__/helpers/selected-code.js";
import { copiedCode, selectedCode } from "./code-copy.js";

afterEach(() => {
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

function copy(fixture: CodeSelectionFixture) {
	return copiedCode(selectCode(fixture).selection);
}

describe(copiedCode, () => {
	it.each([false, true])(
		"copies only the split column the selection started in (backward: %s)",
		(backward) => {
			const text = copy({
				markup: `<div><span data-code-line="old" data-row="0">oldFirst</span><span data-code-line="new" data-row="0" data-start>  newFirst</span></div>
				<div><span data-code-line="old" data-row="1">oldMiddle</span><span data-code-line="new" data-row="1"></span></div>
				<div><span data-code-line="old" data-row="2">oldLast</span><span data-code-line="new" data-row="2" data-end>newLast</span></div>`,
				rows: [
					{ old: "oldFirst", new: "  newFirst" },
					{ old: "oldMiddle", new: "" },
					{ old: "oldLast", new: "newLast" },
				],
				start: 1,
				end: 3,
				backward,
			});

			expect(text).toBe(" newFirst\n\nnew");
		},
	);

	it("copies whitespace a line shows as a glyph as the whitespace itself", () => {
		const text = copy({
			markup: `<span data-code-line data-row="0" data-start>→··x·=·1;</span>
			<span data-code-line data-row="1" data-end>y</span>`,
			rows: [{ "": "\t  x = 1;" }, { "": "y" }],
			start: 1,
			end: 1,
		});

		expect(text).toBe("  x = 1;\ny");
	});

	it("copies a line's break when the selection runs on to the next line", () => {
		const text = copy({
			markup: `<span data-code-line data-row="0" data-start>first</span>
			<span data-code-line data-row="1" data-end>second</span>`,
			rows: [{ "": "first" }, { "": "second" }],
			start: 0,
			end: 0,
		});

		expect(text).toBe("first\n");
	});

	it("copies the rows the list has not mounted between the two ends", () => {
		const text = copy({
			markup: `<span data-code-line data-row="0" data-start>alpha</span>
			<div class="spacer"></div>
			<span data-code-line data-row="3" data-end>delta</span>`,
			rows: [{ "": "alpha" }, { "": "beta" }, {}, { "": "delta" }],
			start: 2,
			end: 3,
		});

		expect(text).toBe("pha\nbeta\ndel");
	});

	it("copies through the last line's break when the drag ends past every line", () => {
		const text = copy({
			markup: `<div><span data-code-line="old" data-row="0" data-start>first</span></div>
			<div><span data-code-line="old" data-row="1">second</span></div>
			<div><span data-end> </span><span data-code-line="new" data-row="2">other</span></div>`,
			rows: [{ old: "first" }, { old: "second" }, { new: "other" }],
			start: 1,
			end: 0,
		});

		expect(text).toBe("irst\nsecond\n");
	});

	it("stops a split selection that ends in the other column where its own column's row starts", () => {
		const text = copy({
			markup: `<div><span data-code-line="old" data-row="0">oldFirst</span><span data-code-line="new" data-row="0" data-start>  newFirst</span></div>
			<div><span data-code-line="old" data-row="1">oldMiddle</span><span data-code-line="new" data-row="1"></span></div>
			<div><span data-code-line="old" data-row="2" data-end>oldLast</span><span data-code-line="new" data-row="2">newLast</span></div>`,
			rows: [
				{ old: "oldFirst", new: "  newFirst" },
				{ old: "oldMiddle", new: "" },
				{ old: "oldLast", new: "newLast" },
			],
			start: 1,
			end: 3,
		});

		expect(text).toBe(" newFirst\n\n");
	});

	describe("when copy is the page's own", () => {
		it.each([
			{
				name: "a selection that ends in prose",
				markup: `<span data-code-line data-row="0" data-start>source</span><p data-prose-selection data-end>comment</p>`,
				start: 0,
				end: 4,
			},
			{
				name: "a selection that starts outside code",
				markup: `<p data-start>heading</p><span data-code-line data-row="0" data-end>source</span>`,
				start: 0,
				end: 4,
			},
			{
				name: "a selection that ends in another code surface",
				markup: `<span data-code-line data-row="0" data-start>source</span><div data-code-selection><span data-code-line data-row="0" data-end>other</span></div>`,
				start: 0,
				end: 4,
			},
			{
				name: "a collapsed selection",
				markup: `<span data-code-line data-row="0" data-start data-end>source</span>`,
				start: 2,
				end: 2,
			},
		])("leaves $name to native copy", ({ markup, start, end }) => {
			const text = copy({ markup, rows: [{ "": "source" }], start, end });

			expect(text).toBeUndefined();
		});
	});
});

describe(selectedCode, () => {
	it("holds the stretch of the row's text the selection covers", () => {
		const { surface, selection } = selectCode({
			markup: `<span data-code-line data-row="0">const min = 1;</span>
			<span data-code-line data-row="1" data-start data-end>const max = 2500;</span>`,
			rows: [{ "": "const min = 1;" }, { "": "const max = 2500;" }],
			start: 12,
			end: 16,
		});

		const selected = selectedCode(selection, surface);

		expect(selected).toEqual({ row: 1, side: "", from: 12, to: 16 });
	});

	it.each([false, true])(
		"holds the stretch on the split side the selection was made in (backward: %s)",
		(backward) => {
			const { surface, selection } = selectCode({
				markup: `<div><span data-code-line="old" data-row="0">const max = 1500;</span><span data-code-line="new" data-row="0" data-start data-end>const max = 2500;</span></div>`,
				rows: [{ old: "const max = 1500;", new: "const max = 2500;" }],
				start: 12,
				end: 13,
				backward,
			});

			const selected = selectedCode(selection, surface);

			expect(selected).toEqual({ row: 0, side: "new", from: 12, to: 13 });
		},
	);

	it("holds the row through the end of its text when the selection runs to the next row's start", () => {
		const { surface, selection } = selectCode({
			markup: `<span data-code-line data-row="0" data-start>first</span>
			<span data-code-line data-row="1" data-end>second</span>`,
			rows: [{ "": "first" }, { "": "second" }],
			start: 0,
			end: 0,
		});

		const selected = selectedCode(selection, surface);

		expect(selected).toEqual({ row: 0, side: "", from: 0, to: 5 });
	});

	it("holds the last row through the end of its text when the selection runs past every row", () => {
		const { surface, selection } = selectCode({
			markup: `<span data-code-line data-row="0" data-start>first</span><p data-end>after</p>`,
			rows: [{ "": "first" }],
			start: 2,
			end: 1,
		});

		const selected = selectedCode(selection, surface);

		expect(selected).toEqual({ row: 0, side: "", from: 2, to: 5 });
	});

	describe("when the selection holds no stretch of one row's text", () => {
		it.each([
			{
				name: "a selection over two rows' text",
				markup: `<span data-code-line data-row="0" data-start>first</span><span data-code-line data-row="1" data-end>second</span>`,
				start: 1,
				end: 2,
			},
			{
				name: "a selection of a line's break alone",
				markup: `<span data-code-line data-row="0" data-start>first</span><span data-code-line data-row="1" data-end>second</span>`,
				start: 5,
				end: 0,
			},
			{
				name: "a collapsed selection",
				markup: `<span data-code-line data-row="0" data-start data-end>first</span>`,
				start: 2,
				end: 2,
			},
			{
				name: "a selection that starts outside code",
				markup: `<p data-start>heading</p><span data-code-line data-row="0" data-end>first</span>`,
				start: 0,
				end: 2,
			},
			{
				name: "a selection that ends in prose",
				markup: `<span data-code-line data-row="0" data-start>first</span><p data-prose-selection data-end>comment</p>`,
				start: 0,
				end: 2,
			},
			{
				name: "a selection that runs on to the start of a later row",
				markup: `<span data-code-line data-row="0" data-start>first</span><span data-code-line data-row="1">second</span><span data-code-line data-row="2" data-end>third</span>`,
				start: 1,
				end: 0,
			},
		])("holds nothing for $name", ({ markup, start, end }) => {
			const { surface, selection } = selectCode({
				markup,
				rows: [{ "": "first" }, { "": "second" }, { "": "third" }],
				start,
				end,
			});

			const selected = selectedCode(selection, surface);

			expect(selected).toBeUndefined();
		});

		it("holds nothing for a selection made in another surface", () => {
			const { selection } = selectCode({
				markup: `<span data-code-line data-row="0" data-start data-end>first</span>`,
				rows: [{ "": "first" }],
				start: 0,
				end: 2,
			});

			const selected = selectedCode(selection, document.createElement("div"));

			expect(selected).toBeUndefined();
		});
	});
});
