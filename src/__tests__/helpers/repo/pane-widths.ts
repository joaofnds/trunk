import type { PaneWidths } from "../../../lib/repo/pane-fit.js";

export function sidebarWidths(
	width: number,
	{ open }: Pick<PaneWidths, "open"> = { open: true },
): PaneWidths {
	return { width, floor: 80, ceiling: 600, open };
}

export function detailPaneWidths(
	width: number,
	{ open }: Pick<PaneWidths, "open"> = { open: true },
): PaneWidths {
	return { width, floor: 200, ceiling: 700, open };
}
