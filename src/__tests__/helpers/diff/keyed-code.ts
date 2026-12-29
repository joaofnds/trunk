import { codeKeys } from "../../../lib/diff/code-keys.js";

export function keyedCode({ withSides } = { withSides: false }): {
	pressed: readonly string[];
	code: HTMLElement;
	detach(): void;
} {
	document.body.innerHTML = `<div id="code"><button id="grip">12</button></div>`;
	const code = document.querySelector<HTMLElement>("#code");
	if (!code) throw new Error("Missing code fixture");

	const pressed: string[] = [];
	const detach = codeKeys({
		step: (by) => pressed.push(`step ${by}`),
		open: () => pressed.push("open"),
		...(withSides && {
			toSide: (side: "old" | "new") => pressed.push(`side ${side}`),
		}),
	})(code);

	return { pressed, code, detach: () => detach?.() };
}

export function pressKeyOn(
	target: Element,
	key: string,
	init: KeyboardEventInit = {},
) {
	const event = new KeyboardEvent("keydown", {
		key,
		bubbles: true,
		cancelable: true,
		...init,
	});
	target.dispatchEvent(event);

	return event;
}

export function linesOn(...rows: readonly number[]): (row: number) => boolean {
	return (row) => rows.includes(row);
}
