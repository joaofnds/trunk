import type { ContentMode } from "../files/diff-modes.js";

export interface DiffLoad {
	readonly loading: boolean;
	readonly error: string | null;
	/** The lines are the wrong shape rather than merely old, so the viewer
	 *  hides them through the fetch. */
	readonly payloadStale: boolean;
	/** The window already speaks of another commit, so what a stale payload
	 *  leaves up comes down as well: a rendered file, an empty commit's sign
	 *  and a failure to load. */
	readonly superseded: boolean;
	retry(): void;
}

export interface DiffRead {
	readonly loading: boolean;
	readonly error: string | null;
	readonly mode: ContentMode | null;
}

interface LoadView {
	readonly read: () => DiffRead;
	readonly contentMode: () => ContentMode;
	readonly retry: () => void;
}

export function readInAnotherMode(read: DiffRead, asked: ContentMode): boolean {
	return read.error === null && read.mode !== asked;
}

export function loadOf({ read, contentMode, retry }: LoadView): DiffLoad {
	return {
		get loading() {
			return read().loading;
		},
		get error() {
			return read().error;
		},
		get payloadStale() {
			return readInAnotherMode(read(), contentMode());
		},
		superseded: false,
		retry,
	};
}
