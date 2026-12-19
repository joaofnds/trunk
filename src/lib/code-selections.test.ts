import { afterEach, describe, expect, it } from "vitest";
import {
	mountCode,
	nextSelectionChange,
	selectMarked,
} from "../__tests__/helpers/selected-code.js";
import type { SelectedCode } from "./code-copy.js";
import { codeSelections } from "./code-selections.js";

const RETRY = {
	markup: `<span data-code-line data-row="0" data-start data-end>const max = 2500;</span>`,
	rows: [{ "": "const max = 2500;" }],
};
const NUMBER = { start: 12, end: 16 };
const SELECTED_NUMBER: SelectedCode = { row: 0, side: "", from: 12, to: 16 };

const detached: (() => void)[] = [];

afterEach(() => {
	for (const detach of detached.splice(0)) detach();
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

function reportsFrom(surface: HTMLElement): (SelectedCode | undefined)[] {
	const reports: (SelectedCode | undefined)[] = [];
	const detach = codeSelections((selected) => reports.push(selected))(surface);
	if (detach) detached.push(detach);
	return reports;
}

function press(type: "pointerdown" | "pointerup") {
	document.dispatchEvent(new PointerEvent(type, { bubbles: true }));
}

describe(codeSelections, () => {
	it("reports the code the keys select", async () => {
		const reports = reportsFrom(mountCode(RETRY));

		selectMarked(NUMBER);
		await nextSelectionChange();

		expect(reports).toEqual([SELECTED_NUMBER]);
	});

	it("reports nothing while a press is still selecting", async () => {
		const reports = reportsFrom(mountCode(RETRY));
		press("pointerdown");

		selectMarked(NUMBER);
		await nextSelectionChange();

		expect(reports).toEqual([]);
	});

	it("reports the code selected as the press lifts", async () => {
		const reports = reportsFrom(mountCode(RETRY));
		press("pointerdown");
		selectMarked(NUMBER);
		await nextSelectionChange();

		press("pointerup");

		expect(reports).toEqual([SELECTED_NUMBER]);
	});

	it("reports the code the keys select after a press lifts", async () => {
		const reports = reportsFrom(mountCode(RETRY));
		press("pointerdown");
		press("pointerup");

		selectMarked(NUMBER);
		await nextSelectionChange();

		expect(reports).toEqual([undefined, SELECTED_NUMBER]);
	});

	it("reports nothing once it is detached", async () => {
		const reports: (SelectedCode | undefined)[] = [];
		const detach = codeSelections((selected) => reports.push(selected))(
			mountCode(RETRY),
		);
		detach?.();

		selectMarked(NUMBER);
		await nextSelectionChange();

		expect(reports).toEqual([]);
	});

	it("reports no code once the selection leaves it", async () => {
		const reports = reportsFrom(mountCode(RETRY));
		selectMarked(NUMBER);
		await nextSelectionChange();

		document.getSelection()?.removeAllRanges();
		await nextSelectionChange();

		expect(reports).toEqual([SELECTED_NUMBER, undefined]);
	});
});
