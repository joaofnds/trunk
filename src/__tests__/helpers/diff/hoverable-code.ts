import { codeHovers } from "../../../lib/diff/code-hover.js";
import { shownElement } from "./shown-element.js";
import { stackLines } from "./stacked-lines.js";

interface Pointed {
	readonly row: number;
	readonly side: string;
}

const FOUR_LINES = `${[0, 1, 2, 3].map((row) => `<div><span id="line-${row}" data-code-line data-row="${row}">x</span></div>`).join("")}<p id="below"></p>`;

export function hoverableCode(markup: string, hasLine = () => true) {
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

export function stackedCode() {
	const fixture = hoverableCode(FOUR_LINES);
	stackLines(Array.from(document.querySelectorAll("[data-code-line]")), 20);

	return fixture;
}

export function leaveCode(init: MouseEventInit): void {
	shownElement("[data-code-selection]").dispatchEvent(
		new MouseEvent("mouseleave", init),
	);
}

export function moveOver(selector: string, init: MouseEventInit = {}): void {
	shownElement(selector).dispatchEvent(
		new MouseEvent("mousemove", { bubbles: true, clientX: 1, ...init }),
	);
}
