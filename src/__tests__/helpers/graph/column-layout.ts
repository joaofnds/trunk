import { MESSAGE_FLOOR } from "../../../lib/graph/column-widths.js";
import { TABLE_INSET_X } from "../../../lib/graph/graph-constants.js";
import {
	columnWidth,
	headerCell,
	resizeHandle,
	SIZED_COLUMNS,
} from "../graph-columns.js";
import { GRAPH_PILLS } from "../graph-layers.js";

export function columnLayoutOf(container: HTMLElement) {
	return {
		columns: SIZED_COLUMNS.map((column) => ({
			column,
			width: columnWidth(container, column),
			floor: resizeHandle(container, column).getAttribute("aria-valuemin"),
			header: headerCell(container, column).textContent?.trim(),
		})),
		pills: container.querySelector(GRAPH_PILLS)?.textContent,
	};
}

export function columnRoomIn(width: number): number {
	return width - 2 * TABLE_INSET_X - MESSAGE_FLOOR;
}
