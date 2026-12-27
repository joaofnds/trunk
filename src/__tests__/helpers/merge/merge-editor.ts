import { fireEvent, screen, within } from "@testing-library/svelte";
import { repliesShown } from "../replies-shown.js";

export const SAVE = "Save and Mark Resolved";
export const TAKE_ALL_CURRENT = "Take All Current";
export const RESET = "Reset merge selections";

const TITLES = {
	current: "Current (Ours)",
	incoming: "Incoming (Theirs)",
} as const;
export type Side = keyof typeof TITLES;

export function output(): HTMLTextAreaElement {
	return screen.getByRole("textbox", { name: "Merge output" });
}

export async function typeOutput(value: string): Promise<void> {
	await fireEvent.input(output(), { target: { value } });
}

export function paintedOutput(): HTMLElement {
	const paint = output().parentElement?.querySelector("pre");
	if (!paint) throw new Error("expected the output to be drawn");

	return paint;
}

export function keptDraft(): HTMLTextAreaElement {
	return screen.getByRole("textbox", { name: "Previous merge draft" });
}

export function pane(side: Side): HTMLElement {
	return screen.getByRole("region", { name: TITLES[side] });
}

export function scrollerOf(side: Side): HTMLElement {
	return within(pane(side)).getByTestId("merge-side-lines");
}

export function lineText(side: Side, line: string): Node {
	const cell = within(pane(side)).getByText(line);
	const text = Array.from(cell.childNodes).find(
		(node) => node.nodeValue === line,
	);
	if (!text) throw new Error(`expected ${line} to be drawn`);

	return text;
}

export function selection(): Selection {
	const selected = document.getSelection();
	if (!selected) throw new Error("expected the page to hold a selection");

	return selected;
}

export function line(text: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(text) });
}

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

export function selectionIn(field: HTMLTextAreaElement) {
	const { selectionStart, selectionEnd, selectionDirection } = field;
	return [selectionStart, selectionEnd, selectionDirection];
}

export function baseReader() {
	return within(screen.getByRole("dialog", { name: "Merge Base · Full File" }));
}

export function conflictChoices(): HTMLElement | null {
	return screen.queryByRole("group", { name: "Resolve conflict 1" });
}

export function pathActions(): HTMLElement {
	return screen.getByRole("button", { name: "Path actions for src/theme.ts" });
}
