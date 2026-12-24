import { displayPath, type FileKey } from "../files/file-status.js";
import type { LineSpan } from "../files/shown-file.js";
import type { HistoryScope } from "./file-history.js";
import type { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { PressTarget } from "./history-press.svelte.js";

interface Followed {
	readonly path: FileKey;
	readonly lines?: LineSpan;
}

export interface HistoryWords {
	readonly title: string;
	readonly reading: string;
	readonly nothing: string;
	readonly uncommitted: string;
}

export interface HistoryNames extends HistoryWords {
	readonly path: string;
	readonly scope: string | null;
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

function askedPart(
	visit: Pick<FileHistoryVisit, "file" | "pressed" | "reached">,
): Followed | null {
	if (visit.file !== null && visit.reached === undefined) return null;

	return pressedPart(visit.pressed?.target);
}

function pressedPart(target: PressTarget | undefined): Followed | null {
	if (target === undefined) return null;

	return target.kind === "file"
		? { path: target.shown.path }
		: { path: target.shown.path, lines: target.shown.lines };
}

function scopeName(
	visit: Pick<FileHistoryVisit, "pressed" | "reached">,
	asked: Followed | null,
): string | null {
	if (visit.pressed?.target.kind === "lines" && visit.reached !== undefined) {
		return reachedName(visit.reached);
	}

	return asked?.lines === undefined ? null : linesName(asked.lines);
}

function reachedName(reached: HistoryScope): string {
	return reached.lines === undefined ? "Whole file" : linesName(reached.lines);
}

function linesName({ first, last }: LineSpan): string {
	return first === last ? `Line ${first}` : `Lines ${first}–${last}`;
}
