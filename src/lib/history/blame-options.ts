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

/** Git detects moves within the file wherever it detects copies from other
 *  files, so that choice holds while copies are detected. */
export function detectionEntries(detection: Detection): DetectionEntry[] {
	return [
		{
			text: "Ignore Whitespace",
			checked: detection.ignoreWhitespace,
			enabled: true,
			chosen: {
				...detection,
				ignoreWhitespace: !detection.ignoreWhitespace,
			},
		},
		{
			text: "Detect Lines Moved Within the File",
			checked: detection.moves || detection.copies,
			enabled: !detection.copies,
			chosen: { ...detection, moves: !detection.moves },
		},
		{
			text: "Detect Lines Moved or Copied from Other Files",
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
		: { action: "Retry", hint: "Click to retry." };
}

function detectionFrom(held: unknown): Detection {
	const choices = savedRecord(held);

	return {
		ignoreWhitespace: savedBoolean(choices.ignoreWhitespace, {
			fallback: PLAIN_DETECTION.ignoreWhitespace,
		}),
		moves: savedBoolean(choices.moves, { fallback: PLAIN_DETECTION.moves }),
		copies: savedBoolean(choices.copies, { fallback: PLAIN_DETECTION.copies }),
	};
}
