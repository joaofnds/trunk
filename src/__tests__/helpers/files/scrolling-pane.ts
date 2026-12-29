import { fireEvent } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { stubLayout } from "../layout-stub.js";

export async function scrollTo(
	element: HTMLElement,
	top: number,
): Promise<void> {
	element.scrollTop = top;
	await fireEvent.scroll(element);
}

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
		measure: (element) =>
			element.getAttribute("role") === "listbox"
				? { top: -pane.scrollTop, height: listHeight }
				: undefined,
	});

	return pane;
}
