// What is read back from the saved file can be anything once another version, or
// the user by hand, has written it.

export function savedBoolean(saved: unknown, fallback: boolean): boolean {
	return typeof saved === "boolean" ? saved : fallback;
}

export function savedNumber(saved: unknown, fallback: number): number {
	return typeof saved === "number" ? saved : fallback;
}

/** The saved value when it is one of `options`. */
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

/** The saved record, or an empty one when what is saved is not a record. */
export function savedRecord(saved: unknown): Record<string, unknown> {
	return isSavedRecord(saved) ? { ...saved } : {};
}

/** The entries of a saved list, or none when it is not a list. */
export function savedEntries(saved: unknown): unknown[] {
	return Array.isArray(saved) ? saved : [];
}

/** The strings in a saved list, or none when it is not a list. */
export function savedStrings(saved: unknown): string[] {
	return savedEntries(saved).filter((entry) => typeof entry === "string");
}
