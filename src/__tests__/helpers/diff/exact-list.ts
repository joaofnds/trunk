import { render } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import ExactVirtualList from "../../../components/diff/ExactVirtualList.svelte";
import { DIFF_ROWS } from "../diff-parts.js";
import { stubLayout } from "../layout-stub.js";
import { nothingDrawn } from "../nothing-drawn.js";

export const ROW_HEIGHT = 18;

export const VIEWPORT_HEIGHT = 200;

export const numberedItem = createRawSnippet<[unknown, number]>((_, index) => ({
	render: () => `<div data-index="${index()}"></div>`,
}));

export function mountExactList(count: number, rowHeight: number = ROW_HEIGHT) {
	return mountHeights(Array.from({ length: count }, () => rowHeight));
}

export function mountHeights(
	heights: readonly (number | string)[],
	trailingSpace = 0,
) {
	stubLayout({ width: 800, height: VIEWPORT_HEIGHT });

	return render(ExactVirtualList, {
		props: {
			items: heights.map((_, index) => index),
			heights,
			contentWidth: "1000px",
			trailingSpace,
			renderItem: numberedItem,
			rangeEdgeAt: () => undefined,
			over: nothingDrawn,
		},
	});
}

export function heightOf(
	container: Element,
	selector: string,
): string | undefined {
	return container.querySelector<HTMLElement>(selector)?.style.height;
}

export function rowIndices(container: Element): number[] {
	return Array.from(
		container.querySelectorAll<HTMLElement>("[data-index]"),
		(row) => Number(row.dataset.index),
	);
}

export function rowsTop(container: Element): string | undefined {
	return container.querySelector<HTMLElement>(DIFF_ROWS)?.style.top;
}
