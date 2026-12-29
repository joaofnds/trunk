/** `VirtualList` reads two heights from the DOM, the viewport's and a row's,
 *  and jsdom returns 0 for both. A stub that answers one number for every
 *  element makes one row fill the viewport, so the visible range stays pinned
 *  at 0 and no test can exercise a scrolled graph. */

import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import { reportSizes } from "./fake-resize-observer.js";
import { type LayoutBox, stubLayout } from "./layout-stub.js";
import {
	LIST_CONTENT,
	LIST_FRAME,
	LIST_ROWS,
	LIST_VIEWPORT,
} from "./list-parts.js";

/** Taller than any fixture's content, so every row fits and nothing is culled.
 *  The render goldens mount at this height and are pinned to the unscrolled
 *  state; a shorter viewport there would move all 121 of them. */
export const UNSCROLLED_VIEWPORT_HEIGHT = 4000;

/** `HunkView` withholds its rows entirely until the pane measures wider than
 *  zero, so a diff opened under a headless DOM renders no hunks at all. */
const VIEWPORT_WIDTH = 1200;

interface VirtualListLayoutOptions {
	readonly viewportHeight?: number | undefined;
	readonly rowHeight?: number;
}

/** Lays out by role every element of every list until the running test ends, and reports
 *  the size of each one observed, since a list never told of its rows' size keeps the
 *  styled height it was given and hides a wrong measured one. */
export function stubVirtualListLayout({
	viewportHeight = UNSCROLLED_VIEWPORT_HEIGHT,
	rowHeight = ROW_HEIGHT,
}: VirtualListLayoutOptions = {}): void {
	const width = VIEWPORT_WIDTH;

	reportSizes();
	stubLayout({
		width,
		height: viewportHeight,
		measure: (element) =>
			measureByRole(element, viewportHeight, rowHeight, width),
	});
}

/**
 * The roles that measure differently. Everything else keeps the shared
 * default box, which is what the pre-existing stub gave every element.
 *
 * A row is identified by `data-original-index`, the attribute `VirtualList`
 * itself puts on each item wrapper.
 */
function measureByRole(
	element: Element,
	viewportHeight: number,
	rowHeight: number,
	width: number,
): Partial<LayoutBox> | undefined {
	if (element.matches("[data-original-index]")) {
		return { height: rowHeight, width };
	}

	if (element.matches(LIST_ROWS)) {
		return { height: element.childElementCount * rowHeight, width };
	}

	if (element.matches(`${LIST_VIEWPORT}, ${LIST_FRAME}`)) {
		return { height: viewportHeight, width };
	}

	// The content element is as tall as the list made it: it carries an inline
	// `height` the list computes from the row height and the item count, and
	// reporting the viewport's height there would hide every overflow.
	if (element.matches(LIST_CONTENT)) {
		return { height: inlineHeight(element) ?? viewportHeight, width };
	}

	return undefined;
}

function inlineHeight(element: Element): number | undefined {
	const declared = (element as HTMLElement).style?.height;
	if (!declared?.endsWith("px")) return undefined;

	const parsed = Number.parseFloat(declared);

	return Number.isFinite(parsed) ? parsed : undefined;
}
