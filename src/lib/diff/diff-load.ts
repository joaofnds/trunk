export interface DiffLoad {
	readonly loading: boolean;
	readonly error: string | null;
	/** The window already speaks of another commit, so what a stale diff leaves
	 *  up comes down as well: a rendered file, an empty commit's sign and a
	 *  failure to load. */
	readonly superseded: boolean;
	retry(): void;
}
