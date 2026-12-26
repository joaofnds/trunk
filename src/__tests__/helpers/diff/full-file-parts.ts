import { tick } from "svelte";
import { DIFF_CONTENT, DIFF_VIEWPORT, LINE_CODE } from "../diff-parts.js";
import { reportWidthOf } from "../fake-resize-observer.js";
import { setLayout } from "../layout-stub.js";

export function contentStyle(): string {
	const content = document.querySelector(DIFF_CONTENT);
	return content?.getAttribute("style") ?? "";
}

export function firstLine(): Element | null {
	return document.querySelector(LINE_CODE);
}

function lineArea(): HTMLElement {
	const area = document.querySelector<HTMLElement>("[data-pane]");
	if (!area) throw new Error("the file is not on screen");

	return area;
}

export function fileViewport(): Element {
	const scroller = document.querySelector(DIFF_VIEWPORT);
	if (!scroller) throw new Error("the file is not on screen");

	return scroller;
}

export function resizablePane() {
	const pane = reportWidthOf(
		(target) => target.matches("[data-pane], [data-measured-row]"),
		900,
	);

	return {
		async narrowTo(width: number, threadHeight = 0): Promise<void> {
			setLayout(lineArea(), { width });
			pane.resize(width, threadHeight);
			await tick();
			await tick();
		},
	};
}
