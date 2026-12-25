import type { Thread } from "../command-replies.js";
import { rangeOn } from "./comment-matching.js";
import { type ThreadLocation, threadLocation } from "./thread-location.js";

const WHOLE_FILE = "Whole file";

export function linesInWords({ start, end, wholeFile }: ThreadLocation) {
	if (wholeFile) return WHOLE_FILE;

	if (start === end) return `Line ${start}`;

	return `Lines ${start}–${end}`;
}

export function lineSuffix({ start, end, wholeFile }: ThreadLocation) {
	return wholeFile ? "" : `:L${start}-L${end}`;
}

export function fullLocation(location: ThreadLocation) {
	return `${location.path}${lineSuffix(location)}`;
}

export function splitPath(path: string) {
	const name = path.lastIndexOf("/") + 1;
	return { directory: path.slice(0, name), name: path.slice(name) };
}

export function diffLabel(
	thread: Thread,
	{ split }: { split: boolean },
): string | null {
	const location = threadLocation(thread);
	if (location === null) return null;

	const { start, end, wholeFile } = location;
	if (wholeFile) return WHOLE_FILE;

	if (start === end) return `L${start}`;

	return `Comment on ${sideWord(thread, split)}lines ${start}–${end}`;
}

function sideWord(thread: Thread, split: boolean) {
	if (rangeOn(thread, "Old")) return "before ";

	if (split && rangeOn(thread, "New")) return "after ";

	return "";
}
