import { fireEvent, screen } from "@testing-library/svelte";
import { textsOf } from "./texts-of.js";

/** The row of a diff line, its numbers and marks included. */
export function lineOf(text: string): HTMLElement {
	return screen.getByText(text).closest(".diff-line") as HTMLElement;
}

/** The line numbers beside a row, the old side's before the new side's. */
export function numbersBeside(row: Element): string[] {
	return textsOf(row, ".gutter-num").map((number) => number.trim());
}

/** The handle beside a line that arms a selection. A press on the code itself
 *  selects text instead. */
export function gutterOf(text: string): HTMLElement {
	return gripIn(text, ".diff-line");
}

/** The handle beside a line of a file shown whole, which takes a click rather
 *  than a press. */
export function fullFileGutterOf(text: string): HTMLElement {
	return gripIn(text, "[data-flat-index]");
}

function gripIn(text: string, row: string): HTMLElement {
	const grip = screen
		.getByText(text)
		.closest(row)
		?.querySelector<HTMLElement>("[data-gutter-grip]");
	if (!grip) throw new Error(`no gutter grip for "${text}"`);

	return grip;
}

export function rowOf(text: string): HTMLElement {
	return screen.getByText(text).closest("[data-line-index]") as HTMLElement;
}

export async function pressLine(text: string) {
	await fireEvent.mouseDown(gutterOf(text));
	await fireEvent.mouseUp(window);
}

/** Drags from the line that reads `from` to the one that reads `to`. */
export async function selectLines(from: string, to: string) {
	await fireEvent.mouseDown(gutterOf(from));
	await fireEvent.mouseOver(screen.getByText(to), { buttons: 1 });
	await fireEvent.mouseUp(window);
}

/** The control on a selection's last line that opens a comment on it. */
export function selectionComment(): HTMLElement {
	return screen.getByRole("button", { name: /^Comment on \d+ lines?$/ });
}

export function viewportOf(container: Element): HTMLElement {
	return container.querySelector(".exact-virtual-viewport") as HTMLElement;
}

/** Has `viewport` stop at its last screenful of `contentHeight`, as a browser
 *  does and jsdom does not. */
export function clampScrollTop(viewport: HTMLElement, contentHeight: number) {
	let top = 0;
	Object.defineProperty(viewport, "scrollTop", {
		get: () => top,
		set(next: number) {
			top = Math.max(0, Math.min(next, contentHeight - viewport.clientHeight));
		},
	});
}
