import { fireEvent, screen } from "@testing-library/svelte";
import { DIFF_LINE, DIFF_VIEWPORT, LINE_NUMBER } from "../diff-parts.js";
import { textsOf } from "../texts-of.js";

export function lineOf(text: string): HTMLElement {
	return screen.getByText(text).closest(DIFF_LINE) as HTMLElement;
}

export function numbersBeside(row: Element): string[] {
	return textsOf(row, LINE_NUMBER).map((number) => number.trim());
}

export function gutterOf(text: string): HTMLElement {
	return gripIn(text, DIFF_LINE);
}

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

export async function selectLines(from: string, to: string) {
	await fireEvent.mouseDown(gutterOf(from));
	await fireEvent.mouseOver(screen.getByText(to), { buttons: 1 });
	await fireEvent.mouseUp(window);
}

export function selectionComment(): HTMLElement {
	return screen.getByRole("button", { name: /^Comment on \d+ Lines?$/ });
}

export function viewportOf(container: Element): HTMLElement {
	return container.querySelector(DIFF_VIEWPORT) as HTMLElement;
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
