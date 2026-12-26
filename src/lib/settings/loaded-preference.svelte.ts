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
	#reading: Promise<boolean> | null = null;
	#settled = $state(false);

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

	/** Whether the first read has ended, with the saved value or without it. */
	get settled(): boolean {
		return this.#settled;
	}

	/** Reads the saved value unless it was read already, and answers whether it
	 *  has been. */
	load(): Promise<boolean> {
		this.#reading = this.#reading
			? this.#reading.then((read) => read || this.#take())
			: this.#take();

		return this.#reading;
	}

	/** Shows the user's change, which `keep` saves. */
	change(edit: Edit<T>): void {
		this.#value = edit(this.#value);
		this.#unreadEdits?.push(edit);
	}

	/** Shows `previous` again in place of changes that were refused. */
	takeBack(previous: T): void {
		this.#value = previous;
		if (this.#unreadEdits) this.#unreadEdits = [];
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
		const read = await this.load();
		if (!read) {
			this.#reportUnsaved();
			return;
		}

		await this.preference.save(this.#value).catch(() => this.#reportUnsaved());
	}

	async #take(): Promise<boolean> {
		const read = await this.#readSaved();
		this.#settled = true;

		return read;
	}

	async #readSaved(): Promise<boolean> {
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
