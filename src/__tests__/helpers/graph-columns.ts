import { fireEvent } from "@testing-library/svelte";
import { onTestFinished, vi } from "vitest";
import {
	type ColumnVisibility,
	EVERY_COLUMN_SHOWN,
} from "../../lib/column-visibility.js";
import { reportWidthOf } from "./fake-resize-observer.js";
import { repliesShown } from "./replies-shown.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

/** The columns with a width of their own. The message takes what they leave. */
export const SIZED_COLUMNS = [
	"ref",
	"graph",
	"diff",
	"author",
	"date",
	"sha",
] as const;

export function hideColumns(
	host: RepositoryReadHost,
	...hidden: (keyof ColumnVisibility)[]
): void {
	host.preferences.set("column_visibility", {
		...EVERY_COLUMN_SHOWN,
		...Object.fromEntries(hidden.map((column) => [column, false])),
	});
}

/** Reports the commit list, and nothing else, at a width the test sets, so the
 *  virtual list keeps the observer it gets everywhere else. */
export function observeListAt(width: number) {
	const list = reportWidthOf(
		(target) => target.getAttribute("role") === "listbox",
		width,
	);
	onTestFinished(() => {
		vi.unstubAllGlobals();
	});

	return {
		resize: async (next: number) => {
			list.resize(next);
			await repliesShown();
		},
	};
}

export function columnHeader(container: HTMLElement): HTMLElement {
	return container.querySelector("[data-testid=column-header]") as HTMLElement;
}

export function headerCell(
	container: HTMLElement,
	column: string,
): HTMLElement {
	const cells = [...columnHeader(container).children];
	const cell = cells.find((c) => c.getAttribute("data-column") === column);
	if (!(cell instanceof HTMLElement)) {
		const found = cells.map((c) => c.getAttribute("data-column")).join(", ");
		throw new Error(`no header cell for "${column}"; found: ${found}`);
	}

	return cell;
}

export function resizeHandle(container: HTMLElement, column: string): Element {
	return headerCell(container, column).querySelector(
		"[role=slider]",
	) as Element;
}

/** Drags the divider of `column` sideways by `dx` points. */
export async function dragColumn(
	container: HTMLElement,
	column: string,
	dx: number,
): Promise<void> {
	await fireEvent.mouseDown(resizeHandle(container, column), { clientX: 500 });
	await fireEvent(window, new MouseEvent("mousemove", { clientX: 500 + dx }));
	await fireEvent(window, new MouseEvent("mouseup"));
	await repliesShown();
}

export async function pressOnColumn(
	container: HTMLElement,
	column: string,
	key: string,
): Promise<void> {
	await fireEvent.keyDown(resizeHandle(container, column), { key });
	await repliesShown();
}

/** Gives `column` back to its fit. */
export async function doubleClickColumn(
	container: HTMLElement,
	column: string,
): Promise<void> {
	await fireEvent.dblClick(resizeHandle(container, column));
	await repliesShown();
}

/** The width `cell` is drawn at. jsdom inherits custom properties and never
 *  substitutes `var()`, so this resolves it the way the engine would. */
export function renderedWidth(cell: HTMLElement): number {
	const width = getComputedStyle(cell).width;
	const reference = /^var\((--[\w-]+)\)$/.exec(width);

	return Number.parseFloat(
		reference
			? getComputedStyle(cell).getPropertyValue(reference[1]).trim()
			: width,
	);
}

export function columnWidth(container: HTMLElement, column: string): number {
	return renderedWidth(headerCell(container, column));
}

export function sizedTotal(container: HTMLElement): number {
	return SIZED_COLUMNS.map((column) => columnWidth(container, column)).reduce(
		(sum, width) => sum + width,
		0,
	);
}
