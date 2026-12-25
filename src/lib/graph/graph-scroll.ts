export interface RowGeometry {
	readonly rowHeight: number;
	readonly viewportHeight: number;
}

export function centredRowTop(
	index: number,
	{ rowHeight, viewportHeight }: RowGeometry,
): number {
	return Math.max(0, index * rowHeight - viewportHeight / 2 + rowHeight / 2);
}

export function openingScrollTop(
	headIndex: number,
	geometry: RowGeometry,
): number {
	if ((headIndex + 1) * geometry.rowHeight <= geometry.viewportHeight) return 0;

	return centredRowTop(headIndex, geometry);
}
