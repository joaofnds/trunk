import { codeText } from "../../lib/code-copy.js";

/** A code surface's markup and the text of its rows. */
export interface CodeSurfaceFixture {
	/** The surface's markup. `data-start` and `data-end` mark the elements
	 *  whose first text node holds each end of a selection made in it. */
	markup: string;
	/** Each row's text by side, "" for a one-column surface. */
	rows: Record<string, string>[];
}

/** Where a selection runs, from `start` in the `data-start` element to `end`
 *  in the `data-end` one, made from its end back where `backward`. */
export interface MarkedSelection {
	start: number;
	end: number;
	backward?: boolean;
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

/** Selects `from` to `to` of the text `element` shows, counted in UTF-16 code
 *  units across its text nodes. */
export function selectText(
	element: Element,
	{ from, to }: { from: number; to: number },
): Selection {
	const selection = document.getSelection();
	if (!selection) throw new Error("Missing selection");

	const [anchor, anchorOffset] = textPoint(element, from);
	const [focus, focusOffset] = textPoint(element, to);
	selection.setBaseAndExtent(anchor, anchorOffset, focus, focusOffset);
	return selection;
}

function textPoint(element: Element, offset: number): [Text, number] {
	const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
	let passed = 0;
	for (let node = walker.nextNode(); node; node = walker.nextNode()) {
		const length = node.textContent?.length ?? 0;
		if (offset <= passed + length) return [node as Text, offset - passed];
		passed += length;
	}
	throw new Error(`No text at ${offset}`);
}

/** Mounts a code surface and selects in it. */
export function selectCode(fixture: CodeSelectionFixture): {
	surface: HTMLElement;
	selection: Selection;
} {
	const surface = mountCode(fixture);
	return { surface, selection: selectMarked(fixture) };
}

/** The next time the page reports its selection changed, which jsdom does
 *  from a task it queues after the change. */
export function nextSelectionChange(): Promise<void> {
	return new Promise((resolve) => {
		document.addEventListener("selectionchange", () => resolve(), {
			once: true,
		});
	});
}
