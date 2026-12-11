/**
 * A preference shown before its saved value is read. A change the user makes
 * first is replayed over the saved value once it arrives, since a late read
 * would otherwise undo it, and a read that fails leaves the value as it was.
 */
export interface LoadedPreference<T> {
	readonly value: T;
	/** Applies the user's change, which a later read replays over what it reads. */
	change(edit: (current: T) => T): void;
	/** Sets the value as the user's choice, which a later read leaves alone. */
	choose(next: T): void;
	/** Reads the saved value, and calls `onunread` when it cannot be read. */
	load(read: () => Promise<T>, onunread: () => void): void;
	/**
	 * Saves the value once the saved one has been read, reading it again when
	 * the last read failed, and calls `onunsaved` when it cannot. Settles once
	 * the save is made or reported. The value is saved whole, so a save made
	 * without the saved value would erase the parts the user did not change.
	 */
	save(
		write: (value: T) => Promise<void>,
		onunsaved: () => void,
	): Promise<void>;
}

export function loadedPreference<T>(initial: T): LoadedPreference<T> {
	let value = $state(initial);
	let unreadEdits: ((current: T) => T)[] | undefined = [];
	let readSaved: () => Promise<boolean> = () => Promise.resolve(false);
	let reading: Promise<boolean> = Promise.resolve(false);

	function change(edit: (current: T) => T): void {
		value = edit(value);
		unreadEdits?.push(edit);
	}

	return {
		get value(): T {
			return value;
		},
		change,
		choose(next: T): void {
			change(() => next);
		},
		load(read: () => Promise<T>, onunread: () => void): void {
			readSaved = () => {
				reading = read().then(
					(saved) => {
						if (unreadEdits) {
							value = unreadEdits.reduce(
								(current, edit) => edit(current),
								saved,
							);
							unreadEdits = undefined;
						}

						return true;
					},
					() => {
						onunread();
						return false;
					},
				);
				return reading;
			};
			void readSaved();
		},
		async save(
			write: (value: T) => Promise<void>,
			onunsaved: () => void,
		): Promise<void> {
			const read = (await reading) || (await readSaved());
			if (!read) {
				onunsaved();
				return;
			}

			await write(value).catch(onunsaved);
		},
	};
}
