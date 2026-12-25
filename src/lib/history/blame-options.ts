import type { Detection } from "../command-arguments.js";
import {
	isSavedRecord,
	savedBoolean,
	savedRecord,
} from "../settings/saved-values.js";

export const PLAIN_DETECTION: Detection = {
	ignoreWhitespace: false,
	moves: false,
	copies: false,
};

interface DetectionEntry {
	readonly text: string;
	readonly checked: boolean;
	readonly enabled: boolean;
	readonly chosen: Detection;
}

export function storedDetections(stored: unknown): Record<string, Detection> {
	const detections: Record<string, Detection> = {};
	for (const [repoPath, held] of Object.entries(savedRecord(stored))) {
		if (isSavedRecord(held)) {
			detections[repoPath] = detectionFrom(held.detection);
		}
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

interface RetryOffer {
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
	const choices = savedRecord(held);

	return {
		ignoreWhitespace: savedBoolean(
			choices.ignoreWhitespace,
			PLAIN_DETECTION.ignoreWhitespace,
		),
		moves: savedBoolean(choices.moves, PLAIN_DETECTION.moves),
		copies: savedBoolean(choices.copies, PLAIN_DETECTION.copies),
	};
}
