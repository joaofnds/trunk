import { invokeForUpdate, safeInvoke } from "../invoke.js";

/** Something of the user's kept from one launch to the next. */
export interface Preference<T> {
	read(): Promise<T>;
	save(value: T): Promise<void>;
}

/** The preference saved under `key`. `parse` gives the value for whatever is
 *  saved there, which is null before the first save and can be anything once
 *  another version, or the user by hand, has written the file. */
export function preference<T>(
	key: string,
	parse: (saved: unknown) => T,
): Preference<T> {
	return {
		read: async () => parse(await readPreference(key)),
		save: (value) => savePreference(key, value),
	};
}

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

export function savedRecord(saved: unknown): Record<string, unknown> {
	return typeof saved === "object" && saved !== null ? { ...saved } : {};
}

/** The strings in a saved list, or none when it is not a list. */
export function savedStrings(saved: unknown): string[] {
	if (!Array.isArray(saved)) return [];

	return saved.filter((entry) => typeof entry === "string");
}

/** What is saved under `key`. */
export function readPreference(key: string): Promise<unknown> {
	return safeInvoke("prefs_get", { key });
}

/** What is saved under `key`, read while an update holds every other call back. */
export function readPreferenceForUpdate(
	key: string,
	permit: string,
): Promise<unknown> {
	return invokeForUpdate(permit, "prefs_get", { key });
}

const writing = new Set<Promise<void>>();
const latest = new Map<string, unknown>();
const unfinished: (() => Promise<unknown> | undefined)[] = [];
let generation = 0;

/** Saves a preference. An update that restarts the app saves the latest value
 *  of each again, since writes made close together can land in either order. */
export function savePreference(key: string, value: unknown): Promise<void> {
	latest.set(key, value);

	return writePreference(key, value);
}

/** Saves a preference that an update does not save again. */
export async function writePreference(
	key: string,
	value: unknown,
): Promise<void> {
	generation += 1;
	const write = safeInvoke("prefs_set", { key, value });
	writing.add(write);
	try {
		await write;
	} finally {
		writing.delete(write);
	}
}

/** Saves a preference while an update holds every other write back. */
export async function savePreferenceForUpdate(
	key: string,
	value: unknown,
	permit: string,
): Promise<void> {
	await invokeForUpdate(permit, "prefs_set", { key, value });
}

/** Counts the saves asked for, so an update can tell that one came after it
 *  last looked. */
export function preferenceGeneration(): number {
	return generation;
}

/** Has an update wait for work that has yet to save a preference. */
export function finishBeforeUpdate(
	settled: () => Promise<unknown> | undefined,
): void {
	unfinished.push(settled);
}

export async function flushPreferencesForUpdate(permit: string): Promise<void> {
	await Promise.all(unfinished.map((settled) => settled()));
	await Promise.allSettled([...writing]);

	for (const [key, value] of new Map(latest)) {
		await savePreferenceForUpdate(key, value, permit);
	}
}
