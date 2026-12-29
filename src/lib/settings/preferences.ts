import type { UpdatePermit } from "../command-replies.js";
import { invokeForUpdate, safeInvoke } from "../invoke.js";
import { WorkQueues } from "../work-queue.js";

export interface Preference<T> {
	readonly defaultValue: T;
	read(): Promise<T>;
	save(value: T): Promise<void>;
}

/** `parse` is given whatever is saved, which is null before the first save
 *  and can be anything once another version, or the user by hand, has
 *  written the file. */
export function preference<T>(
	key: string,
	parse: (saved: unknown) => T,
): Preference<T> {
	return {
		defaultValue: parse(null),
		async read() {
			const saved = await readPreference(key);
			return parse(saved);
		},
		save: (value) => savePreference(key, value),
	};
}

interface RepositorySetting {
	readonly key: string;
	readonly repoPath: string;
}

/** A repository the user never set this for shows what every repository shared
 *  before each kept its own, which stays saved under the bare key. */
export function repositoryPreference<T>(
	{ key, repoPath }: RepositorySetting,
	parse: (saved: unknown) => T,
): Preference<T> {
	const ownKey = `${key}:${repoPath}`;

	return {
		defaultValue: parse(null),
		async read() {
			// A view opened right after a save would otherwise miss it.
			const own = await queues.run(ownKey, () => readPreference(ownKey));
			if (own !== null) return parse(own);

			const shared = await readPreference(key);

			return parse(shared);
		},
		save: (value) => savePreference(ownKey, value),
	};
}

export function readPreference(key: string): Promise<unknown> {
	return safeInvoke("prefs_get", { key });
}

export function readPreferenceForUpdate(
	key: string,
	permit: UpdatePermit,
): Promise<unknown> {
	return invokeForUpdate(permit, "prefs_get", { key });
}

// Two saves of one preference made close together could otherwise land in either
// order, since the backend answers each on a thread of its own.
const queues = new WorkQueues();
const unfinished = new Set<Promise<unknown>>();
const latest = new Map<string, unknown>();
const newestSaves = new Map<string, symbol>();
let generation = 0;

/**
 * A save that a newer one of the same preference overtakes while it waits for its
 * turn writes nothing, so a held key costs one write at a time.
 *
 * An update that restarts the app saves the latest value of each again, since one
 * still waiting for its turn is refused once the update holds every write back.
 */
export function savePreference(key: string, value: unknown): Promise<void> {
	const save = Symbol(key);
	newestSaves.set(key, save);

	return inTurn(key, async () => {
		if (newestSaves.get(key) === save) await writeLatest(key, value);
	});
}

export function writePreference(key: string, value: unknown): Promise<void> {
	return inTurn(key, () => write(key, value));
}

/** Nothing is saved when the saved value cannot be read. */
export function updatePreference(
	key: string,
	change: (saved: unknown) => unknown,
): Promise<void> {
	return inTurn(key, async () => {
		const saved = await readPreference(key);
		await writeLatest(key, change(saved));
	});
}

function inTurn(key: string, save: () => Promise<void>): Promise<void> {
	generation += 1;

	return finishBeforeUpdate(queues.run(key, save));
}

/** Makes an update that restarts the app wait for `work`, which saves a
 *  preference after something else. */
export async function finishBeforeUpdate<T>(work: Promise<T>): Promise<T> {
	unfinished.add(work);
	try {
		return await work;
	} finally {
		unfinished.delete(work);
	}
}

function writeLatest(key: string, value: unknown): Promise<void> {
	latest.set(key, value);

	return write(key, value);
}

async function write(key: string, value: unknown): Promise<void> {
	await safeInvoke("prefs_set", { key, value });
}

export async function savePreferenceForUpdate(
	key: string,
	value: unknown,
	permit: UpdatePermit,
): Promise<void> {
	await invokeForUpdate(permit, "prefs_set", { key, value });
}

export function preferenceGeneration(): number {
	return generation;
}

export async function flushPreferencesForUpdate(
	permit: UpdatePermit,
): Promise<void> {
	await Promise.allSettled(unfinished);

	for (const [key, value] of new Map(latest)) {
		await savePreferenceForUpdate(key, value, permit);
	}
}
