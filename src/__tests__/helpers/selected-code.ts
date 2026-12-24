import { codeText } from "../../lib/diff/code-copy.js";

/** A code surface's markup and the text of its rows. */
export interface CodeSurfaceFixture {
	/** The surface's markup. `data-start` and `data-end` mark the elements
	 *  whose first text node holds each end of a selection made in it. */
	readonly markup: string;
	/** Each row's text by side, "" for a one-column surface. */
	readonly rows: readonly Readonly<Record<string, string>>[];
}

/** Where a selection runs, from `start` in the `data-start` element to `end`
 *  in the `data-end` one, made from its end back where `backward`. */
export interface MarkedSelection {
	readonly start: number;
	readonly end: number;
	readonly backward?: boolean;
}

/** A code surface with the page's selection made in it. */
export type CodeSelectionFixture = CodeSurfaceFixture & MarkedSelection;

/** Mounts a code surface whose rows read from `rows`. */
export function mountCode({ markup, rows }: CodeSurfaceFixture): HTMLElement {
	document.body.innerHTML = `<div data-code-selection>${markup}</div>`;
	const surface = document.querySelector<HTMLElement>("[data-code-selection]");
	if (!surface) throw new Error("Missing code surface fixture");

	codeText((row, side) => rows[row]?.[side])(surface);
	return surface;
}

/** Selects between the marked elements of the page. */
export function selectMarked({
	start,
	end,
	backward = false,
}: MarkedSelection): Selection {
	const anchor = document.querySelector("[data-start]")?.firstChild;
	const focus = document.querySelector("[data-end]")?.firstChild;
	const selection = document.getSelection();
	if (!anchor || !focus || !selection)
		throw new Error("Missing selection fixture");

	if (backward) selection.setBaseAndExtent(focus, end, anchor, start);
	else selection.setBaseAndExtent(anchor, start, focus, end);
	return selection;
}

/** Mounts a code surface and selects in it. */
export function selectCode(fixture: CodeSelectionFixture): {
	surface: HTMLElement;
	selection: Selection;
} {
	const surface = mountCode(fixture);
	return { surface, selection: selectMarked(fixture) };
}
