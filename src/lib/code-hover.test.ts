import { afterEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { codeHovers, POINTER_REST_MS } from "./code-hover.js";

afterEach(() => {
	document.body.replaceChildren();
});

interface Pointed {
	row: number;
	side: string;
}

const SPLIT_ROW = `<div><span id="before" data-code-line="old" data-row="2">a</span><span id="after" data-code-line="new" data-row="2">b</span></div>`;
const TWO_LINES = `<div><span id="first" data-code-line data-row="0">one</span></div><div><span id="second" data-code-line data-row="1">two</span></div><span id="grip">1</span>`;

function surface(markup: string) {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const element = document.querySelector<HTMLElement>("[data-code-selection]");
	if (!element) throw new Error("Missing surface fixture");

	const scheduler = new FakeScheduler();
	const pointed: Pointed[] = [];
	const detach = codeHovers(
		(row, side) => pointed.push({ row, side }),
		scheduler,
	)(element);
	return { element, scheduler, pointed, detach };
}

function element(selector: string): Element {
	const found = document.querySelector(selector);
	if (!found) throw new Error(`Missing ${selector}`);
	return found;
}

function move(selector: string, init: MouseEventInit = {}): void {
	element(selector).dispatchEvent(
		new MouseEvent("mousemove", { bubbles: true, clientX: 1, ...init }),
	);
}

describe(codeHovers, () => {
	it("hands over the line the pointer rests on", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#second");
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([{ row: 1, side: "" }]);
	});

	it("hands over nothing while the pointer has not yet rested", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#second");
		scheduler.advanceBy(POINTER_REST_MS - 1);

		expect(pointed).toEqual([]);
	});

	it("hands over the side of a split row the pointer rests on", () => {
		const { scheduler, pointed } = surface(SPLIT_ROW);

		move("#before");
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([{ row: 2, side: "old" }]);
	});

	it("keeps counting while the pointer moves along the same line", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#first", { clientX: 1 });
		scheduler.advanceBy(POINTER_REST_MS - 1);
		move("#first", { clientX: 40 });
		scheduler.advanceBy(1);

		expect(pointed).toEqual([{ row: 0, side: "" }]);
	});

	it("hands over only the line the pointer stops on", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#first", { clientY: 1 });
		scheduler.advanceBy(POINTER_REST_MS - 1);
		move("#second", { clientY: 20 });
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([{ row: 1, side: "" }]);
	});

	it("hands over nothing once the pointer leaves the code", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#first");
		element("[data-code-selection]").dispatchEvent(
			new MouseEvent("mouseleave"),
		);
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([]);
	});

	it("hands over nothing once the pointer moves beside the code", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#first", { clientX: 1 });
		move("#grip", { clientX: 900 });
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([]);
	});

	it("hands over nothing while a button is held, as when selecting text", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#first", { buttons: 1 });
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([]);
	});

	it("hands over nothing once a button is pressed on the line", () => {
		const { scheduler, pointed } = surface(TWO_LINES);

		move("#first");
		element("#first").dispatchEvent(
			new MouseEvent("mousedown", { bubbles: true }),
		);
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([]);
	});

	it("hands over nothing when the code scrolls under a pointer that stays put", () => {
		const { scheduler, pointed } = surface(TWO_LINES);
		move("#first", { clientX: 5, clientY: 5 });
		scheduler.advanceBy(POINTER_REST_MS);

		move("#second", { clientX: 5, clientY: 5 });
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([{ row: 0, side: "" }]);
	});

	it("takes the keyboard's mark off the code once it hands over a line", () => {
		const { element: code, scheduler } = surface(TWO_LINES);
		code.toggleAttribute("data-keyed", true);

		move("#first");
		scheduler.advanceBy(POINTER_REST_MS);

		expect(code).not.toHaveAttribute("data-keyed");
	});

	it("hands over nothing once taken off the code", () => {
		const { scheduler, pointed, detach } = surface(TWO_LINES);

		move("#first");
		detach?.();
		scheduler.advanceBy(POINTER_REST_MS);

		expect(pointed).toEqual([]);
	});
});
