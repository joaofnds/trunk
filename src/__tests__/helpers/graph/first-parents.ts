export function firstParentIn(
	parents: Readonly<Record<string, string | null>>,
) {
	return (oid: string): string | null => parents[oid] ?? null;
}
