import { afterEach, describe, expect, it } from "vitest";
import { stackLines } from "../../__tests__/helpers/stacked-lines.js";
import { codeHovers } from "./code-hover.js";

afterEach(() => {
	document.body.replaceChildren();
});

interface Pointed {
	readonly row: number;
	readonly side: string;
}

const SPLIT_ROW = `<div><span id="before" data-code-line="old" data-row="2">a</span><span id="after" data-code-line="new" data-row="2">b</span></div>`;
const FOUR_LINES = `${[0, 1, 2, 3].map((row) => `<div><span id="line-${row}" data-code-line data-row="${row}">x</span></div>`).join("")}<p id="below"></p>`;
const TWO_LINES = `<div><span id="first" data-code-line data-row="0">one</span></div><div><span id="second" data-code-line data-row="1">two</span></div><span id="grip">1</span>`;

function surface(markup: string, hasLine = () => true) {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const element = document.querySelector<HTMLElement>("[data-code-selection]");
	if (!element) throw new Error("Missing surface fixture");

	const pointed: Pointed[] = [];
	const detach = codeHovers(
		(row, side) => pointed.push({ row, side }),
		hasLine,
	)(element);
	return { element, pointed, detach };
}

function element(selector: string): Element {
	const found = document.querySelector(selector);
	if (!found) throw new Error(`Missing ${selector}`);
	return found;
}

/** Four lines, each 20 tall, with empty space under them. */
function stacked() {
	const fixture = surface(FOUR_LINES);
	stackLines(Array.from(document.querySelectorAll("[data-code-line]")), 20);
	return fixture;
}

function leave(init: MouseEventInit): void {
	element("[data-code-selection]").dispatchEvent(
		new MouseEvent("mouseleave", init),
	);
}

function move(selector: string, init: MouseEventInit = {}): void {
	element(selector).dispatchEvent(
		new MouseEvent("mousemove", { bubbles: true, clientX: 1, ...init }),
	);
}

describe(codeHovers, () => {
	it("hands over the line the pointer moves onto at once", () => {
		const { pointed } = surface(TWO_LINES);

		move("#second");

		expect(pointed).toEqual([{ row: 1, side: "" }]);
	});

	it("hands over the side of a split row the pointer moves onto", () => {
		const { pointed } = surface(SPLIT_ROW);

		move("#before");

		expect(pointed).toEqual([{ row: 2, side: "old" }]);
	});

	it("hands over a line once while the pointer moves along it", () => {
		const { pointed } = surface(TWO_LINES);

		move("#first", { clientX: 1 });
		move("#first", { clientX: 40 });

		expect(pointed).toEqual([{ row: 0, side: "" }]);
	});

	it("hands over each line the pointer moves onto in turn", () => {
		const { pointed } = surface(TWO_LINES);

		move("#first", { clientY: 1 });
		move("#second", { clientY: 20 });

		expect(pointed).toEqual([
			{ row: 0, side: "" },
			{ row: 1, side: "" },
		]);
	});

	it("hands over a line again once the pointer left the code and came back", () => {
		const { pointed } = surface(TWO_LINES);
		move("#first", { clientX: 1 });

		element("[data-code-selection]").dispatchEvent(
			new MouseEvent("mouseleave"),
		);
		move("#first", { clientX: 2 });

		expect(pointed).toEqual([
			{ row: 0, side: "" },
			{ row: 0, side: "" },
		]);
	});

	it("hands over a line again where another file left the reader with no line", () => {
		const { pointed } = surface(TWO_LINES, () => false);
		move("#first", { clientX: 1 });

		move("#first", { clientX: 2 });

		expect(pointed).toEqual([
			{ row: 0, side: "" },
			{ row: 0, side: "" },
		]);
	});

	it("hands over nothing while the pointer is beside the code", () => {
		const { pointed } = surface(TWO_LINES);

		move("#grip", { clientX: 900 });

		expect(pointed).toEqual([]);
	});

	it("hands over nothing while a button is held, as when selecting text", () => {
		const { pointed } = surface(TWO_LINES);

		move("#first", { buttons: 1 });

		expect(pointed).toEqual([]);
	});

	it("hands over nothing when the code scrolls under a pointer that stays put", () => {
		const { pointed } = surface(TWO_LINES);
		move("#first", { clientX: 5, clientY: 5 });

		move("#second", { clientX: 5, clientY: 5 });

		expect(pointed).toEqual([{ row: 0, side: "" }]);
	});

	it("takes the keyboard's mark off the code once it hands over a line", () => {
		const { element: code } = surface(TWO_LINES);
		code.toggleAttribute("data-keyed", true);

		move("#first");

		expect(code).not.toHaveAttribute("data-keyed");
	});

	describe("when the pointer goes off the code faster than the browser tells", () => {
		it("hands over the last line it crossed to the space below", () => {
			const { pointed } = stacked();
			move("#line-1", { clientY: 30 });

			move("#below", { clientY: 200 });

			expect(pointed).toEqual([
				{ row: 1, side: "" },
				{ row: 3, side: "" },
			]);
		});

		it("hands over the last line it crossed out of the pane", () => {
			const { pointed } = stacked();
			move("#line-2", { clientY: 50 });

			leave({ clientY: -40 });

			expect(pointed).toEqual([
				{ row: 2, side: "" },
				{ row: 0, side: "" },
			]);
		});

		it("leaves the reader's line alone where it crossed no other line", () => {
			const { pointed } = stacked();
			move("#line-3", { clientY: 70 });

			move("#below", { clientY: 90 });

			expect(pointed).toEqual([{ row: 3, side: "" }]);
		});

		it("hands over nothing while a button is held", () => {
			const { pointed } = stacked();
			move("#line-1", { clientY: 30 });

			move("#below", { clientY: 200, buttons: 1 });
			leave({ clientY: -40, buttons: 1 });

			expect(pointed).toEqual([{ row: 1, side: "" }]);
		});

		it("counts no line between where it left and where it came back", () => {
			const { pointed } = stacked();
			move("#line-3", { clientY: 70 });
			leave({ clientY: 300 });

			move("#below", { clientY: -10 });

			expect(pointed).toEqual([{ row: 3, side: "" }]);
		});
	});

	it("hands over nothing once taken off the code", () => {
		const { pointed, detach } = surface(TWO_LINES);

		detach?.();
		move("#first");

		expect(pointed).toEqual([]);
	});
});
