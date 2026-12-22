import { type Readable, writable } from "svelte/store";
import { finishBeforeUpdate, type Preference } from "./preferences.js";

/** A preference several mounted views show, each of which sees a change at once. */
export interface SharedPreference<T>
	extends Readable<{ readonly value: T; readonly resolved: boolean }> {
	/** Applies the user's change, and settles once it is saved. */
	update(change: (value: T) => T): Promise<void>;
}

/**
 * Until a read succeeds, changes are kept to replay over the saved value. A
 * later change or mount retries a failed read, so the default shown in the
 * meantime never becomes the basis for a write.
 */
export function sharedPreference<T>(
	defaultValue: T,
	preference: Preference<T>,
): SharedPreference<T> {
	type Change = (value: T) => T;
	type ReadStatus = "loading" | "loaded" | "failed";
	let value = defaultValue;
	let status: ReadStatus = "loading";
	let mounted = false;
	let changes: Change[] = [];
	let restoring: Promise<void> | undefined;
	let writes: Promise<unknown> | undefined;
	const store = writable({ value: defaultValue, resolved: false }, () => {
		mounted = true;
		if (!restoring) {
			publish(changes.length ? value : defaultValue, "loading");
		}
		void Promise.allSettled([restore()]);
		return () => {
			mounted = false;
		};
	});

	function publish(next: T, nextStatus: ReadStatus): void {
		value = next;
		status = nextStatus;
		store.set({ value, resolved: status !== "loading" });
	}

	function enqueueWrite(next: T): Promise<void> {
		const done = (writes ?? Promise.resolve()).then(() =>
			preference.save(next),
		);
		const settled = Promise.allSettled([done]).finally(() => {
			if (writes === settled) writes = undefined;
		});
		writes = settled;

		return done;
	}

	function restore(): Promise<void> {
		if (restoring) return restoring;

		const reading = writes
			? writes.then(() => preference.read())
			: preference.read();
		restoring = reading.then(
			(saved) => {
				restoring = undefined;
				const restored = changes.reduce(
					(value, change) => change(value),
					saved,
				);
				const done = changes.length ? enqueueWrite(restored) : undefined;
				changes = [];
				publish(restored, "loaded");
				return done;
			},
			(error: unknown) => {
				restoring = undefined;
				publish(value, "failed");
				throw error;
			},
		);

		return restoring;
	}

	function update(change: Change): Promise<void> {
		if (!mounted) return Promise.resolve();

		const next = change(value);
		if (status !== "loaded") changes.push(change);
		const done = status === "loaded" ? enqueueWrite(next) : restore();
		publish(next, status);

		return done;
	}

	finishBeforeUpdate(() =>
		changes.length ? Promise.allSettled([restoring]) : writes,
	);

	return { subscribe: store.subscribe, update };
}
