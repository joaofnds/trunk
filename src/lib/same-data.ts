/** A key holding `undefined` counts as absent, the way JSON drops it. */
export function sameData(one: unknown, other: unknown): boolean {
	if (one === other) return true;

	if (Array.isArray(one) && Array.isArray(other)) return sameItems(one, other);

	if (Array.isArray(one) || Array.isArray(other)) return false;

	return hasFields(one) && hasFields(other) && sameFields(one, other);
}

function sameItems(a: readonly unknown[], b: readonly unknown[]): boolean {
	return a.length === b.length && a.every((item, i) => sameData(item, b[i]));
}

type Fields = Readonly<Record<string, unknown>>;

function hasFields(value: unknown): value is Fields {
	return typeof value === "object" && value !== null;
}

function sameFields(one: Fields, other: Fields): boolean {
	const keys = new Set([...Object.keys(one), ...Object.keys(other)]);
	for (const key of keys) if (!sameData(one[key], other[key])) return false;

	return true;
}
