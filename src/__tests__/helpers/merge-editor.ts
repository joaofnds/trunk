import { fireEvent, screen } from "@testing-library/svelte";
import { repliesShown } from "./replies-shown.js";

export const SAVE = "Save and Mark Resolved";
export const TAKE_ALL_CURRENT = "Take All Current";
export const RESET = "Reset merge selections";

const TITLES = {
	current: "Current (Ours)",
	incoming: "Incoming (Theirs)",
} as const;
type Side = keyof typeof TITLES;

export function output(): HTMLTextAreaElement {
	return screen.getByRole("textbox", { name: "Merge output" });
}

export async function typeOutput(value: string): Promise<void> {
	await fireEvent.input(output(), { target: { value } });
}

/** What the user reads in the Output, which is drawn under the text they edit. */
export function paintedOutput(): HTMLElement {
	const paint = output().parentElement?.querySelector("pre");
	if (!paint) throw new Error("expected the output to be drawn");

	return paint;
}

/** The unsaved Output offered back once its file has moved on. */
export function keptDraft(): HTMLTextAreaElement {
	return screen.getByRole("textbox", { name: "Previous merge draft" });
}

export function pane(side: Side): HTMLElement {
	return screen.getByRole("region", { name: TITLES[side] });
}

/** What scrolls the lines of `side`. */
export function scrollerOf(side: Side): HTMLElement {
	const scroller = pane(side).querySelector<HTMLElement>(".overflow-auto");
	if (!scroller) throw new Error(`expected ${TITLES[side]} to scroll`);

	return scroller;
}

/** The line on either side that holds `text`, which a click takes. */
export function line(text: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(text) });
}

/** The heading of the first conflict on `side`, which takes all its lines. */
export function heading(side: Side): HTMLElement {
	return screen.getByRole("button", {
		name: `Take conflict 1 from ${TITLES[side]}`,
	});
}

export async function click(
	element: HTMLElement,
	options: MouseEventInit = {},
): Promise<void> {
	await fireEvent.click(element, options);
	await repliesShown();
}

/** The part of `field` the user selected, and which way. */
export function selectionIn(field: HTMLTextAreaElement) {
	const { selectionStart, selectionEnd, selectionDirection } = field;
	return [selectionStart, selectionEnd, selectionDirection];
}
