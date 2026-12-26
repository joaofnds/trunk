import { render, within } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import VirtualList from "../../../components/graph/VirtualList.svelte";

export const ROW = 20;

export const ROWS = 100;

export function numberedItems(count: number): string[] {
	return Array.from({ length: count }, (_, i) => `item-${i}`);
}

export function listOf(count: number) {
	return {
		items: numberedItems(count),
		rowHeight: ROW,
		renderItem: createRawSnippet<[unknown, number]>((item) => ({
			render: () => `<span>${item()}</span>`,
		})),
		overlay: createRawSnippet<[number, number, number]>(() => ({
			render: () => `<svg data-testid="overlay"></svg>`,
		})),
		minContentWidth: 0,
		hasMore: false,
		onloadmore: () => Promise.resolve(),
		onrangechange: () => {},
	};
}

export function listPart(container: HTMLElement, name: string): HTMLElement {
	return within(container).getByTestId(`list-${name}`);
}

export async function scrollListTo(
	container: HTMLElement,
	top: number,
): Promise<void> {
	const viewport = listPart(container, "viewport");
	viewport.scrollTop = top;
	viewport.dispatchEvent(new Event("scroll"));
	await tick();
}

export function mountedRows(container: Element): {
	first: number;
	last: number;
} {
	const indexes = Array.from(
		container.querySelectorAll<HTMLElement>("[data-original-index]"),
	).map((row) => Number(row.dataset.originalIndex));

	return { first: indexes[0], last: indexes[indexes.length - 1] };
}

export async function mountListScrolledTo(scrollTop: number, count = ROWS) {
	const { container } = render(VirtualList, { props: listOf(count) });
	await tick();
	await scrollListTo(container, scrollTop);

	return container;
}

export function px(element: Element | null): number {
	return Number.parseFloat((element as HTMLElement | null)?.style.top ?? "");
}

export function firstRowPaintsAt(container: HTMLElement): {
	index: number;
	y: number;
} {
	const y =
		px(listPart(container, "document")) + px(listPart(container, "rows"));

	return { index: mountedRows(container).first, y };
}
