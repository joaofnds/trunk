import type { Detection } from "../command-arguments.js";

/** What blame looks past in a repository the reader has set nothing in, as in
 *  a plain `git blame`: nothing. */
export const PLAIN_DETECTION: Detection = {
	ignoreWhitespace: false,
	moves: false,
	copies: false,
};

/** One choice the blame options menu offers, and what it leaves blame looking
 *  past. */
export interface DetectionEntry {
	readonly text: string;
	readonly checked: boolean;
	readonly enabled: boolean;
	readonly chosen: Detection;
}

/** What blame looks past in each repository as the store holds it, any choice it
 *  holds no answer for at its default. */
export function storedDetections(stored: unknown): Record<string, Detection> {
	if (!isRecord(stored)) return {};

	const detections: Record<string, Detection> = {};
	for (const [repoPath, held] of Object.entries(stored)) {
		if (isRecord(held)) detections[repoPath] = detectionFrom(held.detection);
	}

	return detections;
}

/** The changes the options menu offers to look past where the reader has set
 *  `detection`. Git detects moves within the file wherever it detects copies
 *  from other files, so that choice holds while copies are detected. */
export function detectionEntries(detection: Detection): DetectionEntry[] {
	return [
		{
			text: "Ignore whitespace",
			checked: detection.ignoreWhitespace,
			enabled: true,
			chosen: {
				...detection,
				ignoreWhitespace: !detection.ignoreWhitespace,
			},
		},
		{
			text: "Detect lines moved within the file",
			checked: detection.moves || detection.copies,
			enabled: !detection.copies,
			chosen: { ...detection, moves: !detection.moves },
		},
		{
			text: "Detect lines moved or copied from other files",
			checked: detection.copies,
			enabled: true,
			chosen: { ...detection, copies: !detection.copies },
		},
	];
}

/** What a failed blame offers the reader: to blame without the ignore lists
 *  where git refused one, and to read again otherwise. */
export interface RetryOffer {
	readonly action: string;
	readonly hint: string;
}

export function retryOffer(listRefused: boolean): RetryOffer {
	return listRefused
		? {
				action: "Blame without ignore lists",
				hint: "Click to blame without ignore lists.",
			}
		: { action: "Try again", hint: "Click to try again." };
}

function detectionFrom(held: unknown): Detection {
	const choices = isRecord(held) ? held : {};

	return {
		ignoreWhitespace: booleanOr(
			choices.ignoreWhitespace,
			PLAIN_DETECTION.ignoreWhitespace,
		),
		moves: booleanOr(choices.moves, PLAIN_DETECTION.moves),
		copies: booleanOr(choices.copies, PLAIN_DETECTION.copies),
	};
}

function booleanOr(value: unknown, fallback: boolean): boolean {
	return typeof value === "boolean" ? value : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}
