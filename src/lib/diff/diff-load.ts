import type { ContentMode } from "../files/diff-modes.js";

/** How the read behind a diff on show is doing. */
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

interface DiffRead {
	readonly loading: boolean;
	readonly error: string | null;
	/** Whether the lines on hand were read as hunks or as the file whole, or
	 *  null before any arrived. */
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

/** The load of a diff that one read answers for, which nothing supersedes. */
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
