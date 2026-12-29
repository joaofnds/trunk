import type { RowRun } from "./virtual-window.js";

export interface Band {
	readonly top: number;
	readonly bottom: number;
}

export function rowsWithin(
	{ top, bottom }: Band,
	{ rowHeight, count }: { readonly rowHeight: number; readonly count: number },
): RowRun {
	if (count === 0) return { start: 0, end: 0 };

	const start = Math.min(count - 1, Math.max(0, Math.floor(top / rowHeight)));
	const end = Math.min(
		count,
		Math.max(start + 1, Math.ceil(bottom / rowHeight)),
	);

	return { start, end };
}

export function distanceInto({
	open,
	row,
}: {
	readonly open: Band;
	readonly row: Band;
}): number {
	if (row.top < open.top) return row.top - open.top;

	if (row.bottom > open.bottom) return row.bottom - open.bottom;

	return 0;
}
