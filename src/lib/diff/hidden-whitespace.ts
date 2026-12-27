import type { FileStatus } from "../command-replies.js";
import { plural } from "../plural.js";

export function hiddenWhitespace(changes: number): string {
	const verb = changes === 1 ? "is" : "are";

	return `${plural(changes, "whitespace change")} ${verb} hidden`;
}

/** Ends the name of an action on whole files, which takes the hidden changes along. */
export function includingHidden(changes: number): string {
	return changes === 0
		? ""
		: `, including ${plural(changes, "hidden whitespace change")}`;
}

export function hiddenIn(files: readonly FileStatus[]): number {
	return files.reduce(
		(total, file) => total + (file.hidden_whitespace_changes ?? 0),
		0,
	);
}
