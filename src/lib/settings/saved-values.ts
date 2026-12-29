export function savedBoolean(
	saved: unknown,
	{ fallback }: { readonly fallback: boolean },
): boolean {
	return typeof saved === "boolean" ? saved : fallback;
}

export function savedNumber(saved: unknown, fallback: number): number {
	return typeof saved === "number" ? saved : fallback;
}

export function savedOption<T extends string>(
	saved: unknown,
	options: readonly T[],
): T | undefined {
	return options.find((option) => option === saved);
}

export function isSavedRecord(
	saved: unknown,
): saved is Record<string, unknown> {
	return typeof saved === "object" && saved !== null && !Array.isArray(saved);
}

export function savedRecord(saved: unknown): Record<string, unknown> {
	return isSavedRecord(saved) ? { ...saved } : {};
}

export function savedEntries(saved: unknown): unknown[] {
	return Array.isArray(saved) ? saved : [];
}

export function savedStrings(saved: unknown): string[] {
	return savedEntries(saved).filter((entry) => typeof entry === "string");
}
