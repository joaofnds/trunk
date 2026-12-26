import { fireEvent, screen, within } from "@testing-library/svelte";
import { DIFF_LINE, DIFF_VIEWPORT, LINE_CODE } from "../diff-parts.js";
import { lineOf } from "./diff-lines.js";

export function numberOf(text: string): HTMLElement {
	return within(lineOf(text)).getByRole("button", { name: /^Select/ });
}

export function commentAction(): HTMLElement | null {
	return screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ });
}

export function selectedLines(): (string | undefined)[] {
	return Array.from(document.querySelectorAll(`${DIFF_LINE}.in-selection`)).map(
		(row) => row.querySelector(LINE_CODE)?.textContent.trim(),
	);
}

export async function dragOver(text: string, buttons = 1): Promise<void> {
	await fireEvent.mouseOver(screen.getByText(text), { buttons });
}

export async function scrollToLine(index: number): Promise<void> {
	const viewport = document.querySelector(DIFF_VIEWPORT);
	if (!viewport) throw new Error("the file is not on screen");

	viewport.scrollTop = index * 18;
	await fireEvent.scroll(viewport);
}
