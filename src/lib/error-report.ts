import { isInGitsWords, reasonInGitsWords } from "./git-words.js";
import { showToast } from "./toast.svelte.js";
import { TrunkError } from "./trunk-error.js";

export type CouldNot = `Could not ${string}`;

export interface FailureWords {
	readonly sentence: string;
	/** Git's own words, where the sentence is not the reason already. */
	readonly cause: string | null;
}

/** Trunk's own sentence says what failed, so it stands alone. */
export function failureWords(error: unknown, failed: CouldNot): FailureWords {
	const reason = reasonOf(error, "");
	if (reason === "") return { sentence: failed, cause: null };

	return isInGitsWords(error)
		? { sentence: failed, cause: reason }
		: { sentence: reason, cause: null };
}

export function inOneMessage({ sentence, cause }: FailureWords): string {
	if (cause === null) return sentence;

	return cause.includes("\n")
		? `${sentence}:\n${cause}`
		: `${sentence}: ${cause}`;
}

export function errorMessage(error: unknown, failed: CouldNot): string {
	return inOneMessage(failureWords(error, failed));
}

/** What goes after a sentence that already says what failed. */
export function reasonOf(error: unknown, unsaid = "unknown error"): string {
	const message = error instanceof Error ? error.message : error;
	if (typeof message !== "string") return unsaid;

	const reason = isInGitsWords(error) ? reasonInGitsWords(message) : message;

	return reason.trim() ? reason : unsaid;
}

/** A reason that opens with its own "Could not" already says what failed, so
 *  a second one in front of it would only stutter. */
export function failureReport(failed: CouldNot, error: unknown): string {
	const reason = reasonOf(error);

	return reason.startsWith("Could not ")
		? reason
		: inOneMessage({ sentence: failed, cause: reason });
}

export function reportErrorToast(error: unknown, failed: CouldNot): void {
	showFailure(errorMessage(error, failed), error);
}

export function showFailure(message: string, error: unknown): void {
	const repository = error instanceof TrunkError ? error.repository : null;

	showToast(message, "error", { repositoryPath: repository });
}
