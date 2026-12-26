import { afterEach, describe, expect, it } from "vitest";
import {
	clickableCode,
	clickOn,
} from "../../__tests__/helpers/diff/clickable-code.js";
import { codeClicks } from "./code-click.js";

afterEach(() => {
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

describe(codeClicks, () => {
	it("hands over the row a click on its code lands in", () => {
		const { clicked } = clickableCode(
			`<div><span data-code-line data-row="4"><b id="word">retry</b></span></div>`,
		);

		clickOn("#word");

		expect(clicked).toEqual([{ row: 4, side: "" }]);
	});

	it("hands over the side of a split row the click lands in", () => {
		const { clicked } = clickableCode(
			`<div><span data-code-line="old" data-row="2">a</span><span id="after" data-code-line="new" data-row="2">b</span></div>`,
		);

		clickOn("#after");

		expect(clicked).toEqual([{ row: 2, side: "new" }]);
	});

	it("hands over nothing for a click that ends selecting text", () => {
		const { clicked } = clickableCode(
			`<div><span id="code" data-code-line data-row="0">retry(2500)</span></div>`,
		);
		const text = document.querySelector("#code")?.firstChild;
		if (!text) throw new Error("Missing text");

		document.getSelection()?.setBaseAndExtent(text, 0, text, 5);

		clickOn("#code");

		expect(clicked).toEqual([]);
	});

	it("hands over nothing for a click beside the code", () => {
		const { clicked } = clickableCode(
			`<div><span id="number">12</span><span data-code-line data-row="0">a</span></div>`,
		);

		clickOn("#number");

		expect(clicked).toEqual([]);
	});

	it.each([
		{ button: 1, name: "middle" },
		{ button: 2, name: "secondary" },
	])("hands over nothing for a $name button's click", ({ button }) => {
		const { clicked } = clickableCode(
			`<div><span id="code" data-code-line data-row="0">a</span></div>`,
		);

		clickOn("#code", { button });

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
		clickOn("#code");

		expect(clicked).toEqual([]);
	});
});
