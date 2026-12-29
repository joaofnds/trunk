import { isInGitsWords, reasonInGitsWords } from "./git-words.js";
import { showToast } from "./toast.svelte.js";
import { TrunkError } from "./trunk-error.js";

/** How every failure opens, so the app words them all one way. */
export type CouldNot = `Could not ${string}`;

export interface FailureWords {
	readonly sentence: string;
	/** Git's own words, where the sentence is not the reason already. */
	readonly cause: string | null;
}

/** Trunk's own sentence says what failed, so it stands alone. */
export function failureWords(e: unknown, failed: CouldNot): FailureWords {
	const reason = reasonOf(e, "");
	if (reason === "") return { sentence: failed, cause: null };

	return isInGitsWords(e)
		? { sentence: failed, cause: reason }
		: { sentence: reason, cause: null };
}

export function inOneMessage({ sentence, cause }: FailureWords): string {
	if (cause === null) return sentence;

	return cause.includes("\n")
		? `${sentence}:\n${cause}`
		: `${sentence}: ${cause}`;
}

export function errorMessage(e: unknown, failed: CouldNot): string {
	return inOneMessage(failureWords(e, failed));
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

	return reason.startsWith("Could not ")
		? reason
		: inOneMessage({ sentence: failed, cause: reason });
}

export function reportErrorToast(e: unknown, failed: CouldNot): void {
	showFailure(errorMessage(e, failed), e);
}

/** `message` is what to say of `e`, which knows the repository it came from. */
export function showFailure(message: string, e: unknown): void {
	const repository = e instanceof TrunkError ? e.repository : null;

	showToast(message, "error", { repository });
}
