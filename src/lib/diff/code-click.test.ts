import { afterEach, describe, expect, it } from "vitest";
import { codeClicks } from "./code-click.js";

afterEach(() => {
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

interface Clicked {
	readonly row: number;
	readonly side: string;
}

function surface(markup: string): { clicked: readonly Clicked[] } {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const element = document.querySelector<HTMLElement>("[data-code-selection]");
	if (!element) throw new Error("Missing surface fixture");

	const clicked: Clicked[] = [];
	codeClicks((row, side) => clicked.push({ row, side }))(element);
	return { clicked };
}

function click(selector: string, init: MouseEventInit = {}): void {
	const target = document.querySelector(selector);
	if (!target) throw new Error(`Missing ${selector}`);

	target.dispatchEvent(new MouseEvent("click", { bubbles: true, ...init }));
}

describe(codeClicks, () => {
	it("hands over the row a click on its code lands in", () => {
		const { clicked } = surface(
			`<div><span data-code-line data-row="4"><b id="word">retry</b></span></div>`,
		);

		click("#word");

		expect(clicked).toEqual([{ row: 4, side: "" }]);
	});

	it("hands over the side of a split row the click lands in", () => {
		const { clicked } = surface(
			`<div><span data-code-line="old" data-row="2">a</span><span id="after" data-code-line="new" data-row="2">b</span></div>`,
		);

		click("#after");

		expect(clicked).toEqual([{ row: 2, side: "new" }]);
	});

	it("hands over nothing for a click that ends selecting text", () => {
		const { clicked } = surface(
			`<div><span id="code" data-code-line data-row="0">retry(2500)</span></div>`,
		);
		const text = document.querySelector("#code")?.firstChild;
		if (!text) throw new Error("Missing text");

		document.getSelection()?.setBaseAndExtent(text, 0, text, 5);

		click("#code");

		expect(clicked).toEqual([]);
	});

	it("hands over nothing for a click beside the code", () => {
		const { clicked } = surface(
			`<div><span id="number">12</span><span data-code-line data-row="0">a</span></div>`,
		);

		click("#number");

		expect(clicked).toEqual([]);
	});

	it.each([
		{ button: 1, name: "middle" },
		{ button: 2, name: "secondary" },
	])("hands over nothing for a $name button's click", ({ button }) => {
		const { clicked } = surface(
			`<div><span id="code" data-code-line data-row="0">a</span></div>`,
		);

		click("#code", { button });

		expect(clicked).toEqual([]);
	});

	it("stops handing over clicks once detached", () => {
		document.body.innerHTML = `<div data-code-selection><span id="code" data-code-line data-row="0">a</span></div>`;
		const element = document.querySelector<HTMLElement>(
			"[data-code-selection]",
		);
		if (!element) throw new Error("Missing surface fixture");

		const clicked: number[] = [];
		const detach = codeClicks((row) => clicked.push(row))(element);

		detach?.();
		click("#code");

		expect(clicked).toEqual([]);
	});
});
