import { isInGitsWords, reasonInGitsWords } from "./git-words.js";
import { showToast } from "./toast.svelte.js";

/** How every failure opens, so the app words them all one way. */
export type CouldNot = `Could not ${string}`;

/** Trunk's own sentence says what failed, so it stands alone. */
export function errorMessage(e: unknown, failed: CouldNot): string {
	const reason = reasonOf(e, "");
	if (reason === "") return failed;

	return isInGitsWords(e) ? withReason(failed, reason) : reason;
}

/** What goes after a sentence that already says what failed. */
export function reasonOf(e: unknown, unsaid = "unknown error"): string {
	const message = e instanceof Error ? e.message : e;
	if (typeof message !== "string") return unsaid;

	const reason = isInGitsWords(e) ? reasonInGitsWords(message) : message;
	return reason.trim() ? reason : unsaid;
}

/** A reason that opens with its own "Could not" already says what failed, so
 *  a second one in front of it would only stutter. */
export function failureReport(failed: CouldNot, e: unknown): string {
	const reason = reasonOf(e);

	return reason.startsWith("Could not ") ? reason : withReason(failed, reason);
}

export function reportErrorToast(e: unknown, failed: CouldNot): void {
	showToast(errorMessage(e, failed), "error");
}

function withReason(failed: CouldNot, reason: string): string {
	return reason.includes("\n")
		? `${failed}:\n${reason}`
		: `${failed}: ${reason}`;
}
