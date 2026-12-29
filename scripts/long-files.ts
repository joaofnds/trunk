const LIMIT = 300;
const STEP = 50;

/** How many steps of 50 lines a file has begun past its first 300. */
export function fiftiesPastLimit(source: string): number {
	const lines = source.replace(/\n$/, "").split("\n").length;

	return Math.max(0, Math.ceil((lines - LIMIT) / STEP));
}
