import { fireEvent, screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { repliesShown } from "./replies-shown.js";
import { commitThread, lineThread } from "./review-panel-host.js";

/** A line thread and a commit's note, which the panel shows note first. */
export const LINES_AND_NOTE = [
	lineThread("line", "on the lines"),
	commitThread("note", "on the commit"),
];

/** Presses each of `keys` with the focus where it is. */
export async function press(...keys: readonly string[]): Promise<void> {
	for (const key of keys) {
		await fireEvent.keyDown(window, { key });
		await repliesShown();
	}
}

export async function pressOn(target: Element, key: string): Promise<void> {
	await fireEvent.keyDown(target, { key });
	await repliesShown();
}

/** The thread under the cursor. */
export function focusedThread(): HTMLElement | null {
	return document.querySelector<HTMLElement>("article[aria-current='true']");
}

/** The card of the thread that says `text`. */
export function cardSaying(text: string): HTMLElement {
	return screen.getByText(text).closest("article") as HTMLElement;
}

/** Puts a control on the page beside the panel, with the focus in it. */
export function focusOutside<Tag extends "button" | "input">(
	tag: Tag,
): HTMLElementTagNameMap[Tag] {
	const control = document.createElement(tag);
	document.body.append(control);
	control.focus();
	onTestFinished(() => control.remove());

	return control;
}
