import { afterEach, describe, expect, it } from "vitest";
import { codeText, copiedCode } from "./code-copy.js";

afterEach(() => {
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

interface Fixture {
	/** The surface's markup. `data-start` and `data-end` mark the elements
	 *  whose first text node holds each end of the selection. */
	markup: string;
	/** Each row's text by side, "" for a one-column surface. */
	rows: Record<string, string>[];
	start: number;
	end: number;
	backward?: boolean;
}

function copy({ markup, rows, start, end, backward = false }: Fixture) {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const surface = document.querySelector<HTMLElement>("[data-code-selection]");
	const anchor = document.querySelector("[data-start]")?.firstChild;
	const focus = document.querySelector("[data-end]")?.firstChild;
	const selection = document.getSelection();
	if (!surface || !anchor || !focus || !selection)
		throw new Error("Missing selection fixture");

	codeText((row, side) => rows[row]?.[side])(surface);
	if (backward) selection.setBaseAndExtent(focus, end, anchor, start);
	else selection.setBaseAndExtent(anchor, start, focus, end);

	return copiedCode(selection);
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

	it("leaves a selection that ends in prose to native copy", () => {
		const text = copy({
			markup: `<span data-code-line data-row="0" data-start>source</span><p data-prose-selection data-end>comment</p>`,
			rows: [{ "": "source" }],
			start: 0,
			end: 4,
		});

		expect(text).toBeUndefined();
	});
});
