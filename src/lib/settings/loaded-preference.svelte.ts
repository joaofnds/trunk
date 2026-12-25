import { showToast } from "../toast.svelte.js";
import { finishBeforeUpdate, type Preference } from "./preferences.js";

type Edit<T> = (current: T) => T;

/**
 * A preference shown before its saved value is read. A change the user makes
 * first is replayed over the saved value once it arrives, since a late read
 * would otherwise undo it, and a read that fails leaves the value as it was.
 */
export class LoadedPreference<T> {
	#value: T;
	/** What the user changed before the saved value was read, or null since. */
	#unreadEdits: Edit<T>[] | null = [];
	#reading: Promise<boolean> = Promise.resolve(false);

	constructor(
		private readonly preference: Preference<T>,
		/** What a message calls it. */
		private readonly name: string,
	) {
		this.#value = $state.raw(preference.unsaved);
	}

	get value(): T {
		return this.#value;
	}

	async load(): Promise<void> {
		await this.#read();
	}

	/** Shows the user's change, which `keep` saves. */
	change(edit: Edit<T>): void {
		this.#value = edit(this.#value);
		this.#unreadEdits?.push(edit);
	}

	/** Shows `next` and saves it. */
	choose(next: T): void {
		this.change(() => next);
		void this.keep();
	}

	/**
	 * Saves the value once the saved one has been read, reading it again when
	 * the last read failed. The value is saved whole, so a save made without
	 * the saved value would erase the parts the user did not change.
	 */
	keep(): Promise<void> {
		return finishBeforeUpdate(this.#save());
	}

	async #save(): Promise<void> {
		let read = await this.#reading;
		if (!read) read = await this.#read();
		if (!read) {
			this.#reportUnsaved();
			return;
		}

		await this.preference.save(this.#value).catch(() => this.#reportUnsaved());
	}

	/** Answers whether the saved value was read. */
	#read(): Promise<boolean> {
		this.#reading = this.#take();

		return this.#reading;
	}

	async #take(): Promise<boolean> {
		let saved: T;
		try {
			saved = await this.preference.read();
		} catch {
			showToast(`Could not load ${this.name}`, "error");
			return false;
		}

		if (this.#unreadEdits) {
			this.#value = this.#unreadEdits.reduce(
				(value, edit) => edit(value),
				saved,
			);
			this.#unreadEdits = null;
		}
		return true;
	}

	#reportUnsaved(): void {
		showToast(`Could not save ${this.name}`, "error");
	}
}
