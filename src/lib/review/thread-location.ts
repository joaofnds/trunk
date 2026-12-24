import type { Thread } from "../command-replies.js";

/** The lines of a file a thread is about, first to last. */
export interface ThreadLocation {
	readonly path: string;
	readonly start: number;
	readonly end: number;
	/** The thread is about the file, and its lines are only the ones it had. */
	readonly wholeFile: boolean;
}

/**
 * Where a thread points, or null for a note on a whole commit. One pinned to a
 * file's own text points at the lines holding that text now, or at the ones
 * that held it when it was written while nothing newer is known.
 */
export function threadLocation(thread: Thread): ThreadLocation | null {
	const {
		anchor,
		content_pin: pin,
		resolved_start_line: resolved,
		whole_file: wholeFile,
	} = thread;
	if (anchor) {
		return {
			path: anchor.file_path,
			start: anchor.start_line,
			end: anchor.end_line,
			wholeFile,
		};
	}

	if (!pin) return null;

	const start = resolved ?? pin.start_line;
	return {
		path: pin.file_path,
		start,
		end: start + (pin.end_line - pin.start_line),
		wholeFile,
	};
}

export function threadsOnFile(
	threads: readonly Thread[],
	path: string | null,
): Thread[] {
	return threads.filter((thread) => threadLocation(thread)?.path === path);
}
