import { afterEach, describe, expect, it } from "vitest";
import {
	hoverableCode,
	leaveCode,
	moveOver,
	stackedCode,
} from "../../__tests__/helpers/diff/hoverable-code.js";
import { shownElement } from "../../__tests__/helpers/diff/shown-element.js";
import { codeHovers } from "./code-hover.js";

afterEach(() => {
	document.body.replaceChildren();
});

const SPLIT_ROW = `<div><span id="before" data-code-line="old" data-row="2">a</span><span id="after" data-code-line="new" data-row="2">b</span></div>`;
const TWO_LINES = `<div><span id="first" data-code-line data-row="0">one</span></div><div><span id="second" data-code-line data-row="1">two</span></div><span id="grip">1</span>`;

describe(codeHovers, () => {
	it("hands over the line the pointer moves onto at once", () => {
		const { pointed } = hoverableCode(TWO_LINES);

		moveOver("#second");

		expect(pointed).toEqual([{ row: 1, side: "" }]);
	});

	it("hands over the side of a split row the pointer moves onto", () => {
		const { pointed } = hoverableCode(SPLIT_ROW);

		moveOver("#before");

		expect(pointed).toEqual([{ row: 2, side: "old" }]);
	});

	it("hands over a line once while the pointer moves along it", () => {
		const { pointed } = hoverableCode(TWO_LINES);

		moveOver("#first", { clientX: 1 });
		moveOver("#first", { clientX: 40 });

		expect(pointed).toEqual([{ row: 0, side: "" }]);
	});

	it("hands over each line the pointer moves onto in turn", () => {
		const { pointed } = hoverableCode(TWO_LINES);

		moveOver("#first", { clientY: 1 });
		moveOver("#second", { clientY: 20 });

		expect(pointed).toEqual([
			{ row: 0, side: "" },
			{ row: 1, side: "" },
		]);
	});

	it("hands over a line again once the pointer left the code and came back", () => {
		const { pointed } = hoverableCode(TWO_LINES);
		moveOver("#first", { clientX: 1 });

		shownElement("[data-code-selection]").dispatchEvent(
			new MouseEvent("mouseleave"),
		);
		moveOver("#first", { clientX: 2 });

		expect(pointed).toEqual([
			{ row: 0, side: "" },
			{ row: 0, side: "" },
		]);
	});

	it("hands over a line again where another file left the reader with no line", () => {
		const { pointed } = hoverableCode(TWO_LINES, () => false);
		moveOver("#first", { clientX: 1 });

		moveOver("#first", { clientX: 2 });

		expect(pointed).toEqual([
			{ row: 0, side: "" },
			{ row: 0, side: "" },
		]);
	});

	it("hands over nothing while the pointer is beside the code", () => {
		const { pointed } = hoverableCode(TWO_LINES);

		moveOver("#grip", { clientX: 900 });

		expect(pointed).toEqual([]);
	});

	it("hands over nothing while a button is held, as when selecting text", () => {
		const { pointed } = hoverableCode(TWO_LINES);

		moveOver("#first", { buttons: 1 });

		expect(pointed).toEqual([]);
	});

	it("hands over nothing when the code scrolls under a pointer that stays put", () => {
		const { pointed } = hoverableCode(TWO_LINES);
		moveOver("#first", { clientX: 5, clientY: 5 });

		moveOver("#second", { clientX: 5, clientY: 5 });

		expect(pointed).toEqual([{ row: 0, side: "" }]);
	});

	it("takes the keyboard's mark off the code once it hands over a line", () => {
		const { element: code } = hoverableCode(TWO_LINES);
		code.toggleAttribute("data-keyed", true);

		moveOver("#first");

		expect(code).not.toHaveAttribute("data-keyed");
	});

	describe("when the pointer goes off the code faster than the browser tells", () => {
		it("hands over the last line it crossed to the space below", () => {
			const { pointed } = stackedCode();
			moveOver("#line-1", { clientY: 30 });

			moveOver("#below", { clientY: 200 });

			expect(pointed).toEqual([
				{ row: 1, side: "" },
				{ row: 3, side: "" },
			]);
		});

		it("hands over the last line it crossed out of the pane", () => {
			const { pointed } = stackedCode();
			moveOver("#line-2", { clientY: 50 });

			leaveCode({ clientY: -40 });

			expect(pointed).toEqual([
				{ row: 2, side: "" },
				{ row: 0, side: "" },
			]);
		});

		it("leaves the reader's line alone where it crossed no other line", () => {
			const { pointed } = stackedCode();
			moveOver("#line-3", { clientY: 70 });

			moveOver("#below", { clientY: 90 });

			expect(pointed).toEqual([{ row: 3, side: "" }]);
		});

		it("hands over nothing while a button is held", () => {
			const { pointed } = stackedCode();
			moveOver("#line-1", { clientY: 30 });

			moveOver("#below", { clientY: 200, buttons: 1 });
			leaveCode({ clientY: -40, buttons: 1 });

			expect(pointed).toEqual([{ row: 1, side: "" }]);
		});

		it("counts no line between where it left and where it came back", () => {
			const { pointed } = stackedCode();
			moveOver("#line-3", { clientY: 70 });
			leaveCode({ clientY: 300 });

			moveOver("#below", { clientY: -10 });

			expect(pointed).toEqual([{ row: 3, side: "" }]);
		});
	});

	it("hands over nothing once taken off the code", () => {
		const { pointed, detach } = hoverableCode(TWO_LINES);

		detach?.();
		moveOver("#first");

		expect(pointed).toEqual([]);
	});
});
