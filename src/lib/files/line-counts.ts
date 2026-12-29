import type { DiffStat, FileStat, FileStatus } from "../command-replies.js";
import { type FileKey, fileKey } from "./file-status.js";

export type LineCount = Pick<DiffStat, "insertions" | "deletions">;

export type FileLineCounts = ReadonlyMap<FileKey, LineCount>;

export const NOT_COUNTED: FileLineCounts = new Map();

export function lineCountsOf(stats: readonly FileStat[]): FileLineCounts {
	return new Map(stats.map((stat) => [fileKey(stat), stat]));
}

export function linesChangedIn(
	files: readonly FileStatus[],
	counts: FileLineCounts,
): LineCount {
	let insertions = 0;
	let deletions = 0;
	for (const file of files) {
		const lines = counts.get(fileKey(file));
		if (lines === undefined) continue;

		insertions += lines.insertions;
		deletions += lines.deletions;
	}

	return { insertions, deletions };
}
