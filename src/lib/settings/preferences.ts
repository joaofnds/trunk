import type { UpdatePermit } from "../command-replies.js";
import { invokeForUpdate, safeInvoke } from "../invoke.js";
import { WorkQueue } from "../work-queue.js";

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

/** What is saved under `key`. */
export function readPreference(key: string): Promise<unknown> {
	return safeInvoke("prefs_get", { key });
}

/** What is saved under `key`, read while an update holds every other call back. */
export function readPreferenceForUpdate(
	key: string,
	permit: UpdatePermit,
): Promise<unknown> {
	return invokeForUpdate(permit, "prefs_get", { key });
}

// Two saves of one preference made close together could otherwise land in either
// order, since the backend answers each on a thread of its own.
const queues = new Map<string, WorkQueue>();
const writing = new Set<Promise<void>>();
const latest = new Map<string, unknown>();
const unfinished: (() => Promise<unknown> | undefined)[] = [];
let generation = 0;

/** Saves a preference. An update that restarts the app saves the latest value
 *  of each again, since one still waiting for its turn is refused once the update
 *  holds every write back. */
export function savePreference(key: string, value: unknown): Promise<void> {
	return inTurn(key, () => writeLatest(key, value));
}

/** Saves a preference that an update does not save again. */
export function writePreference(key: string, value: unknown): Promise<void> {
	return inTurn(key, () => write(key, value));
}

/** Saves what `change` makes of the value saved under `key`, for a preference that
 *  holds more than the change is about. Nothing is saved when it cannot be read. */
export function updatePreference(
	key: string,
	change: (saved: unknown) => unknown,
): Promise<void> {
	return inTurn(key, async () =>
		writeLatest(key, change(await readPreference(key))),
	);
}

/** Runs `save` once every save of `key` asked for before it is through. */
async function inTurn(key: string, save: () => Promise<void>): Promise<void> {
	generation += 1;
	const queue = queues.get(key) ?? new WorkQueue();
	queues.set(key, queue);

	const saving = queue.run(save);
	writing.add(saving);
	try {
		await saving;
	} finally {
		writing.delete(saving);
	}
}

function writeLatest(key: string, value: unknown): Promise<void> {
	latest.set(key, value);

	return write(key, value);
}

async function write(key: string, value: unknown): Promise<void> {
	await safeInvoke("prefs_set", { key, value });
}

/** Saves a preference while an update holds every other write back. */
export async function savePreferenceForUpdate(
	key: string,
	value: unknown,
	permit: UpdatePermit,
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

export async function flushPreferencesForUpdate(
	permit: UpdatePermit,
): Promise<void> {
	await Promise.all(unfinished.map((settled) => settled()));
	await Promise.allSettled([...writing]);

	for (const [key, value] of new Map(latest)) {
		await savePreferenceForUpdate(key, value, permit);
	}
}
