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
	#readSaved: () => Promise<boolean> = () => Promise.resolve(false);
	#reading: Promise<boolean> = Promise.resolve(false);

	constructor(initial: T) {
		this.#value = $state(initial);
	}

	get value(): T {
		return this.#value;
	}

	/** Applies the user's change, which a later read replays over what it reads. */
	change(edit: Edit<T>): void {
		this.#value = edit(this.#value);
		this.#unreadEdits?.push(edit);
	}

	/** Sets the value as the user's choice, which a later read leaves alone. */
	choose(next: T): void {
		this.change(() => next);
	}

	/** Reads the saved value, and calls `onunread` when it cannot be read. */
	load(read: () => Promise<T>, onunread: () => void): void {
		this.#readSaved = () => {
			this.#reading = this.#take(read, onunread);
			return this.#reading;
		};
		void this.#readSaved();
	}

	/**
	 * Saves the value once the saved one has been read, reading it again when
	 * the last read failed, and calls `onunsaved` when it cannot. Settles once
	 * the save is made or reported. The value is saved whole, so a save made
	 * without the saved value would erase the parts the user did not change.
	 */
	async save(
		write: (value: T) => Promise<void>,
		onunsaved: () => void,
	): Promise<void> {
		let read = await this.#reading;
		if (!read) read = await this.#readSaved();
		if (!read) {
			onunsaved();
			return;
		}

		await write(this.#value).catch(onunsaved);
	}

	/** Answers whether the saved value was read. */
	async #take(read: () => Promise<T>, onunread: () => void): Promise<boolean> {
		let saved: T;
		try {
			saved = await read();
		} catch {
			onunread();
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
}
