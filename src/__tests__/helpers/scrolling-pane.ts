import { fireEvent } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { restoreLayout, stubLayout } from "./layout-stub.js";

/** Scrolls `element` to `top` as the reader would. */
export async function scrollTo(
	element: HTMLElement,
	top: number,
): Promise<void> {
	element.scrollTop = top;
	await fireEvent.scroll(element);
}

/** A pane as high as `viewport` that scrolls a list of `listHeight` laid out
 *  whole inside it. */
export function paneAroundList(
	viewport: number,
	listHeight: number,
): HTMLElement {
	const pane = document.createElement("div");
	pane.style.overflowY = "auto";
	document.body.append(pane);
	onTestFinished(() => pane.remove());
	stubLayout({
		width: 300,
		height: viewport,
		measure: (el) =>
			el.getAttribute("role") === "listbox"
				? { top: -pane.scrollTop, height: listHeight }
				: undefined,
	});
	onTestFinished(restoreLayout);

	return pane;
}
