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

export interface PaneLayout {
	/** The width of the row the panes and the center share. */
	readonly rowWidth: number;
	/** The narrowest the center is drawn, the splitters beside it included. */
	readonly centerFloor: number;
	readonly left: PaneWidths;
	readonly right: PaneWidths;
}

export function fitPanes(layout: PaneLayout): PaneFit {
	const drawn = drawnWidths(layout);

	return {
		left: {
			drawn: drawn.left,
			max: maxWidth(layout, layout.left, drawn.right),
		},
		right: {
			drawn: drawn.right,
			max: maxWidth(layout, layout.right, drawn.left),
		},
	};
}

// When the panes and the center's floor do not fit the row, both panes give
// up the same share of what they hold above their floors, so neither reaches
// its floor first. Past their floors the center gives way instead.
function drawnWidths(layout: PaneLayout): { left: number; right: number } {
	const leftFloor = heldFloor(layout.left);
	const rightFloor = heldFloor(layout.right);
	const left = heldWidth(layout.left);
	const right = heldWidth(layout.right);
	const spare = layout.rowWidth - layout.centerFloor - left - right;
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
function maxWidth(
	layout: PaneLayout,
	pane: PaneWidths,
	otherDrawn: number,
): number {
	const room = layout.rowWidth - layout.centerFloor - otherDrawn;
	return Math.max(pane.floor, Math.min(pane.ceiling, room));
}
