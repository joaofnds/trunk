/**
 * A preference shown before its saved value is read. A value the user
 * chooses first wins over the read, since a late read would otherwise undo
 * it, and a read that fails leaves the initial value in place.
 */
export interface LoadedPreference<T> {
	readonly value: T;
	/** Sets the value as the user's choice, which a later read leaves alone. */
	choose(next: T): void;
	/** Reads the saved value, and calls `onunread` when it cannot be read. */
	load(read: () => Promise<T>, onunread: () => void): void;
}

export function loadedPreference<T>(initial: T): LoadedPreference<T> {
	let value = $state(initial);
	let chosen = false;

	return {
		get value(): T {
			return value;
		},
		choose(next: T): void {
			value = next;
			chosen = true;
		},
		load(read: () => Promise<T>, onunread: () => void): void {
			void read()
				.then((saved) => {
					if (!chosen) value = saved;
				})
				.catch(onunread);
		},
	};
}
