import { codeClicks } from "../../../lib/diff/code-click.js";

interface Clicked {
	readonly row: number;
	readonly side: string;
}

export function clickableCode(markup: string): { clicked: readonly Clicked[] } {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const element = document.querySelector<HTMLElement>("[data-code-selection]");
	if (!element) throw new Error("Missing surface fixture");

	const clicked: Clicked[] = [];
	codeClicks((row, side) => clicked.push({ row, side }))(element);
	return { clicked };
}

export function clickOn(selector: string, init: MouseEventInit = {}): void {
	const target = document.querySelector(selector);
	if (!target) throw new Error(`Missing ${selector}`);

	target.dispatchEvent(new MouseEvent("click", { bubbles: true, ...init }));
}
