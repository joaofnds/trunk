/**
 * Whether two values decoded from the same JSON shape hold the same data:
 * equal primitives, arrays of equal items in order, and objects with the same
 * keys holding equal values. A key holding `undefined` counts as absent, the
 * way JSON drops it.
 */
export function sameData(a: unknown, b: unknown): boolean {
	if (a === b) return true;
	if (Array.isArray(a) && Array.isArray(b)) return sameItems(a, b);
	if (Array.isArray(a) || Array.isArray(b)) return false;

	return hasFields(a) && hasFields(b) && sameFields(a, b);
}

function sameItems(a: readonly unknown[], b: readonly unknown[]): boolean {
	return a.length === b.length && a.every((item, i) => sameData(item, b[i]));
}

type Fields = Readonly<Record<string, unknown>>;

function hasFields(value: unknown): value is Fields {
	return typeof value === "object" && value !== null;
}

function sameFields(a: Fields, b: Fields): boolean {
	const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
	for (const key of keys) if (!sameData(a[key], b[key])) return false;

	return true;
}
