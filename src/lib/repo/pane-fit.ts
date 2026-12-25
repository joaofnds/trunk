export interface PaneWidths {
	/** The width the user gave the pane. */
	readonly width: number;
	readonly floor: number;
	readonly ceiling: number;
	/** Whether the view draws the pane: not while it is collapsed or the view has none. */
	readonly open: boolean;
}

export interface FittedPane {
	/** The width the layout draws the pane at: none while it is closed. */
	readonly drawn: number;
	/** The widest a resize may take the pane, which leaves the center its floor. */
	readonly max: number;
}

export interface PaneFit {
	readonly left: FittedPane;
	readonly right: FittedPane;
}

interface PaneRow {
	/** The width of the row the panes and the center share. */
	readonly width: number;
	/** The narrowest the center is drawn, the splitters beside it included. */
	readonly centerFloor: number;
	readonly left: PaneWidths;
	readonly right: PaneWidths;
}

export function fitPanes(row: PaneRow): PaneFit {
	const drawn = drawnWidths(row);

	return {
		left: {
			drawn: drawn.left,
			max: maxWidth(row, row.left, drawn.right),
		},
		right: {
			drawn: drawn.right,
			max: maxWidth(row, row.right, drawn.left),
		},
	};
}

// When the panes and the center's floor do not fit the row, both panes give
// up the same share of what they hold above their floors, so neither reaches
// its floor first. Past their floors the center gives way instead.
function drawnWidths(row: PaneRow): { left: number; right: number } {
	const leftFloor = heldFloor(row.left);
	const rightFloor = heldFloor(row.right);
	const left = heldWidth(row.left);
	const right = heldWidth(row.right);
	const spare = row.width - row.centerFloor - left - right;
	if (spare >= 0) return { left, right };

	const leftAbove = left - leftFloor;
	const rightAbove = right - rightFloor;
	const kept = Math.max(0, 1 + spare / (leftAbove + rightAbove));

	return {
		left: Math.floor(leftFloor + leftAbove * kept),
		right: Math.floor(rightFloor + rightAbove * kept),
	};
}

function heldWidth(pane: PaneWidths): number {
	return pane.open ? Math.max(pane.width, pane.floor) : 0;
}

function heldFloor(pane: PaneWidths): number {
	return pane.open ? pane.floor : 0;
}

// An open pane is drawn at least its floor wide, so a maximum under the floor
// would sit below the value its divider reports.
function maxWidth(row: PaneRow, pane: PaneWidths, otherDrawn: number): number {
	const room = row.width - row.centerFloor - otherDrawn;
	return Math.max(pane.floor, Math.min(pane.ceiling, room));
}
