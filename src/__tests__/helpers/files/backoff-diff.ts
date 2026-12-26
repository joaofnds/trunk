import type { DiffLine, FileDiff } from "../../../lib/command-replies.js";
import { changedFile } from "../changed-file.js";

export function backoffDiff(overrides: Partial<FileDiff> = {}): FileDiff {
	return { ...changedFile([], "src/backoff.ts"), ...overrides };
}

export function backoffLine(
	origin: DiffLine["origin"],
	old_lineno: number | null,
	new_lineno: number | null,
): DiffLine {
	return {
		origin,
		content: "retry(2500)",
		old_lineno,
		new_lineno,
		spans: [],
		pairing: { kind: "unknown" },
	};
}
