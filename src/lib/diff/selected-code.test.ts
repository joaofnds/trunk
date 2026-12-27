import { afterEach, describe, expect, it } from "vitest";
import { selectedCode } from "../../__tests__/helpers/diff/selected-code.js";
import { SelectedCode } from "./selected-code.js";

afterEach(() => {
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

const THREE_ROWS = {
	markup: `<span data-code-line data-row="0" data-start>alpha</span>
		<span data-code-line data-row="1">beta</span>
		<span data-code-line data-row="2" data-end>gamma</span>`,
	rows: [{ "": "alpha" }, { "": "beta" }, { "": "gamma" }],
};

describe(SelectedCode, () => {
	it.each([
		{ row: 0, columns: { from: 2, to: Number.POSITIVE_INFINITY } },
		{ row: 1, columns: { from: 0, to: Number.POSITIVE_INFINITY } },
		{ row: 2, columns: { from: 0, to: 3 } },
		{ row: 3, columns: undefined },
	])("holds columns $columns of row $row", ({ row, columns }) => {
		const selected = selectedCode({ ...THREE_ROWS, start: 2, end: 3 });

		expect(selected?.columnsOf(row)).toEqual(columns);
	});

	it("holds nothing of a row it ends at the start of", () => {
		const selected = selectedCode({ ...THREE_ROWS, start: 2, end: 0 });

		expect(selected?.columnsOf(2)).toBeUndefined();
	});

	it("holds the same rows when it is dragged upward", () => {
		const selected = selectedCode({
			...THREE_ROWS,
			start: 2,
			end: 3,
			backward: true,
		});

		expect(selected?.columnsOf(0)).toEqual({
			from: 2,
			to: Number.POSITIVE_INFINITY,
		});
	});
});
