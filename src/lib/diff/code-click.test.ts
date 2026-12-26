import { afterEach, describe, expect, it } from "vitest";
import {
	clickableCode,
	clickOn,
} from "../../__tests__/helpers/diff/clickable-code.js";
import { shownElement } from "../../__tests__/helpers/diff/shown-element.js";
import { selectText } from "../../__tests__/helpers/select-text.js";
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
		selectText(shownElement("#code"));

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
		const { clicked, detach } = clickableCode(
			`<span id="code" data-code-line data-row="0">a</span>`,
		);

		detach();
		clickOn("#code");

		expect(clicked).toEqual([]);
	});
});
