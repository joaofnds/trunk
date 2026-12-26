/**
 * The layout jsdom does not do, for a mounted `VirtualList`.
 *
 * `VirtualList` reads two different heights from the DOM and jsdom returns 0 for
 * both: the scroll viewport's content box, which sets how many rows fit, and the
 * box of the rows it mounted, which gives the row height every offset is computed
 * from. A stub that answers one number for every element conflates them.
 * At 4000 for both, the list measured a 4000px row, one row filled the viewport,
 * and the visible range stayed pinned at 0 whatever viewport height it was given,
 * so no test could exercise a scrolled graph.
 *
 * So measure by role instead. The viewport gets the height the test asked for, a
 * row gets the real row height, and the list's own arithmetic decides the rest.
 */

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
		measure: (el) => measureByRole(el, viewportHeight, rowHeight, width),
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
	el: Element,
	viewportHeight: number,
	rowHeight: number,
	width: number,
): Partial<LayoutBox> | undefined {
	if (el.matches("[data-original-index]")) return { height: rowHeight, width };

	if (el.matches(LIST_ROWS)) {
		return { height: el.childElementCount * rowHeight, width };
	}

	if (el.matches(`${LIST_VIEWPORT}, ${LIST_FRAME}`)) {
		return { height: viewportHeight, width };
	}

	// The content element is as tall as the list made it: it carries an inline
	// `height` the list computes from the row height and the item count, and
	// reporting the viewport's height there would hide every overflow.
	if (el.matches(LIST_CONTENT)) {
		return { height: inlineHeight(el) ?? viewportHeight, width };
	}

	return undefined;
}

function inlineHeight(el: Element): number | undefined {
	const declared = (el as HTMLElement).style?.height;
	if (!declared?.endsWith("px")) return undefined;

	const parsed = Number.parseFloat(declared);
	return Number.isFinite(parsed) ? parsed : undefined;
}
