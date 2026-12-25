const WIDER_THAN_ANY_WINDOW = 2000;

export function lineEndTabStop(columns: number): number {
	return Math.max(WIDER_THAN_ANY_WINDOW, columns + 1);
}
