import { displayPath, type FileKey } from "../files/file-status.js";
import type { LineSpan } from "../files/shown-file.js";
import type { HistoryScope } from "./file-history.js";
import type { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { PressTarget } from "./history-press.svelte.js";

/** What a history is called for: a file or a block of its lines. */
interface Followed {
	readonly path: FileKey;
	readonly lines?: LineSpan;
}

/** How a history is titled and how its reading is said to stand. */
export interface HistoryWords {
	readonly title: string;
	readonly reading: string;
	readonly nothing: string;
	readonly uncommitted: string;
}

/** How the pane names the history on show. */
export interface HistoryNames extends HistoryWords {
	/** The file followed, as a reader knows it, empty while none is. */
	readonly path: string;
	/** The part of the file followed at the commit a press reached, or what the
	 *  reader asked about otherwise, or null for a whole file's history. */
	readonly scope: string | null;
	/** What the listed versions are of. */
	readonly versions: string;
}

const OF_FILE: HistoryWords = {
	title: "File history",
	reading: "Reading the file's history…",
	nothing: "No commit changed this file.",
	uncommitted: "Never committed. No commit holds this file yet.",
};

const OF_LINES: HistoryWords = {
	title: "Line history",
	reading: "Reading the lines' history…",
	nothing: "No commit changed these lines.",
	uncommitted: "No commit holds these lines yet.",
};

export function historyNames(
	visit: Pick<FileHistoryVisit, "file" | "pressed" | "reached">,
): HistoryNames {
	const followed = visit.file ?? pressedPart(visit.pressed?.target);
	const asked = askedPart(visit) ?? followed;
	const path = followed === null ? "" : displayPath(followed.path);

	return {
		...(asked?.lines === undefined ? OF_FILE : OF_LINES),
		path,
		scope: scopeName(visit, asked),
		versions:
			followed?.lines === undefined
				? path
				: `${linesName(followed.lines).toLowerCase()} of ${path}`,
	};
}

/** What the reader pressed, while the history lists what the press reached,
 *  which is the whole file where only the place between two lines reached it. */
function askedPart(
	visit: Pick<FileHistoryVisit, "file" | "pressed" | "reached">,
): Followed | null {
	if (visit.file !== null && visit.reached === undefined) return null;

	return pressedPart(visit.pressed?.target);
}

function pressedPart(target: PressTarget | undefined): Followed | null {
	if (target === undefined) return null;

	const { path } = target.shown;
	return target.kind === "file"
		? { path }
		: { path, lines: target.shown.lines };
}

function scopeName(
	visit: Pick<FileHistoryVisit, "pressed" | "reached">,
	asked: Followed | null,
): string | null {
	if (visit.pressed?.target.kind === "lines" && visit.reached !== undefined)
		return reachedName(visit.reached);

	return asked?.lines === undefined ? null : linesName(asked.lines);
}

function reachedName(reached: HistoryScope): string {
	return reached.lines === undefined ? "Whole file" : linesName(reached.lines);
}

function linesName({ first, last }: LineSpan): string {
	return first === last ? `Line ${first}` : `Lines ${first}–${last}`;
}
