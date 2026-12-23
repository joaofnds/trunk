import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { installParagraphSelection } from "./paragraph-selection.js";

let uninstall: () => void;

beforeEach(() => {
	document.body.innerHTML = `
		<div style="user-select: none">
			<p id="paragraph" style="user-select: text">first <em id="word">second</em></p>
			<p id="next" style="user-select: text">third</p>
			<span id="chrome" style="user-select: none">button label</span>
			<textarea id="field">draft</textarea>
		</div>`;
	uninstall = installParagraphSelection(document);
});

afterEach(() => {
	uninstall();
	document.getSelection()?.removeAllRanges();
	document.body.replaceChildren();
});

function tripleClick(id: string, init: MouseEventInit = {}) {
	const press = new MouseEvent("mousedown", {
		bubbles: true,
		cancelable: true,
		button: 0,
		detail: 3,
		...init,
	});
	document.getElementById(id)?.dispatchEvent(press);
	return press;
}

function selected() {
	return document.getSelection()?.toString();
}

describe(installParagraphSelection, () => {
	it("selects the block a triple click lands in, climbing out of inline text", () => {
		const press = tripleClick("word");

		expect(selected()).toBe("first second");
		expect(press.defaultPrevented).toBe(true);
	});

	it.each([
		["a double click", { detail: 2 }],
		["a right button", { button: 2 }],
		["shift", { shiftKey: true }],
		["command", { metaKey: true }],
		["control", { ctrlKey: true }],
		["option", { altKey: true }],
	])("leaves a press with %s to the engine", (_, init) => {
		const press = tripleClick("paragraph", init);

		expect(press.defaultPrevented).toBe(false);
		expect(selected()).toBe("");
	});

	it.each([
		["unselectable", "chrome"],
		["editable", "field"],
	])("leaves a triple click on %s content to the engine", (_, id) => {
		const press = tripleClick(id);

		expect(press.defaultPrevented).toBe(false);
		expect(selected()).toBe("");
	});

	it("stops handling presses once uninstalled", () => {
		uninstall();

		const press = tripleClick("paragraph");

		expect(press.defaultPrevented).toBe(false);
	});
});
