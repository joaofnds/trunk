import { showToast } from "./toast.svelte.js";

/** How every failure opens, so the app words them all one way. */
export type CouldNot = `Could not ${string}`;

export function errorMessage(e: unknown, fallback: CouldNot): string {
	return reasonOf(e, fallback);
}

/** What goes after a sentence that already says what failed. */
export function reasonOf(e: unknown, unsaid = "unknown error"): string {
	const message = e instanceof Error ? e.message : e;
	return typeof message === "string" && message.trim() ? message : unsaid;
}

/** A reason that opens with its own "Could not" already says what failed, so
 *  a second one in front of it would only stutter. */
export function failureReport(failed: CouldNot, e: unknown): string {
	const reason = reasonOf(e);

	return reason.startsWith("Could not ") ? reason : `${failed}: ${reason}`;
}

export function reportErrorToast(e: unknown, fallback: CouldNot): void {
	showToast(errorMessage(e, fallback), "error");
}
