import {
	type Readable,
	type Subscriber,
	type Unsubscriber,
	type Writable,
	writable,
} from "svelte/store";
import { finishBeforeUpdate, type Preference } from "./preferences.js";

type Change<T> = (value: T) => T;
type ReadStatus = "loading" | "loaded" | "failed";

interface Shown<T> {
	readonly value: T;
	readonly resolved: boolean;
}

/**
 * A preference several mounted views show, each of which sees a change at once.
 *
 * Until a read succeeds, changes are kept to replay over the saved value. A
 * later change or mount retries a failed read, so the default shown in the
 * meantime never becomes the basis for a write.
 */
export class SharedPreference<T> implements Readable<Shown<T>> {
	#value: T;
	#status: ReadStatus = "loading";
	#mounted = false;
	#changes: Change<T>[] = [];
	#restoring: Promise<void> | undefined;
	#writes: Promise<unknown> | undefined;
	readonly #shown: Writable<Shown<T>>;

	constructor(
		private readonly defaultValue: T,
		private readonly preference: Preference<T>,
	) {
		this.#value = defaultValue;
		this.#shown = writable({ value: defaultValue, resolved: false }, () =>
			this.#mount(),
		);
		finishBeforeUpdate(() =>
			this.#changes.length > 0
				? Promise.allSettled([this.#restoring])
				: this.#writes,
		);
	}

	subscribe(run: Subscriber<Shown<T>>, invalidate?: () => void): Unsubscriber {
		return this.#shown.subscribe(run, invalidate);
	}

	/** Applies the user's change, and settles once it is saved. */
	update(change: Change<T>): Promise<void> {
		if (!this.#mounted) return Promise.resolve();

		const next = change(this.#value);
		const loaded = this.#status === "loaded";
		if (!loaded) this.#changes.push(change);
		const done = loaded ? this.#save(next) : this.#restore();
		this.#publish(next, this.#status);

		return done;
	}

	#mount(): () => void {
		this.#mounted = true;
		if (!this.#restoring) {
			const changed = this.#changes.length > 0;
			this.#publish(changed ? this.#value : this.defaultValue, "loading");
		}
		void Promise.allSettled([this.#restore()]);

		return () => {
			this.#mounted = false;
		};
	}

	#publish(value: T, status: ReadStatus): void {
		this.#value = value;
		this.#status = status;
		this.#shown.set({ value, resolved: status !== "loading" });
	}

	/** Reads the saved value, or waits for the read under way. */
	#restore(): Promise<void> {
		this.#restoring ??= this.#readSaved();
		return this.#restoring;
	}

	async #readSaved(): Promise<void> {
		let saved: T;
		try {
			if (this.#writes) await this.#writes;
			saved = await this.preference.read();
		} catch (error) {
			this.#restoring = undefined;
			this.#publish(this.#value, "failed");
			throw error;
		}

		this.#restoring = undefined;
		const restored = this.#changes.reduce(
			(value, change) => change(value),
			saved,
		);
		const done = this.#changes.length > 0 ? this.#save(restored) : undefined;
		this.#changes = [];
		this.#publish(restored, "loaded");
		await done;
	}

	/** Saves once every write before it is through. */
	#save(value: T): Promise<void> {
		const done = (this.#writes ?? Promise.resolve()).then(() =>
			this.preference.save(value),
		);
		const settled = Promise.allSettled([done]).finally(() => {
			if (this.#writes === settled) this.#writes = undefined;
		});
		this.#writes = settled;

		return done;
	}
}
