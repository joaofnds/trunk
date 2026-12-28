import { type CouldNot, errorMessage } from "../error-report.js";
import type { TrunkError } from "../trunk-error.js";
import { withSafetyCopy } from "./safety-copy.js";

export type RemoteOpKind = "push" | "pull" | "fetch";

export function remoteErrorMessage(
	error: TrunkError,
	attempt: CouldNot,
): string {
	return withSafetyCopy(messageOf(error, attempt), error.pullSafetyCopy);
}

/** For a failure read away from where it happened, so what failed opens it even
 *  where Trunk has a whole sentence for the cause. */
export function remoteErrorReport(
	error: TrunkError,
	attempt: CouldNot,
): string {
	const message = messageOf(error, attempt);

	return withSafetyCopy(
		message.startsWith(attempt) ? message : `${attempt}. ${message}`,
		error.pullSafetyCopy,
	);
}

function messageOf(error: TrunkError, attempt: CouldNot): string {
	const cause = causeOf(error);

	return cause === null
		? errorMessage(error, attempt)
		: `${attempt} because ${cause}`;
}

function causeOf(error: TrunkError): string | null {
	switch (error.code) {
		case "auth_failure":
			return "authentication failed. Check your SSH key or credential helper.";
		case "remote_unreachable":
			return "the remote did not answer. Check your network connection.";
		case "remote_not_found":
			return "the remote repository was not found. Check its address and your access to it.";
		case "non_fast_forward":
		case "push_lease_refused":
			return "the remote has commits you don’t have locally";
		case "not_fast_forward":
			return "this branch and the remote both have new commits. Pull with a merge or a rebase to bring them together.";
		case "tag_exists":
			return "the remote already has a different tag of this name. Delete it from the remote first to replace it.";
		case "no_upstream":
			return "this branch has no upstream on the remote";
		case "no_remote":
			return "this repository has no remote. Add one in a terminal with “git remote add origin” and its address.";
		case "not_on_a_branch":
			return "you are not on a branch. Switch to one or create one here first.";
		case "push_declined":
			return [
				"a branch protection rule or a server-side hook on the remote refused it",
				...whatTheServerSaid(error.message),
			].join("\n");
		default:
			return null;
	}
}

// The server's reason for a refusal, a required review or a protected branch, is
// on the lines git prefixes with "remote:". The rest is git's own summary of the
// refusal, which the sentence above already says.
const SERVER_LINE = /^\s*remote:\s*(\S.*?)\s*$/;

function whatTheServerSaid(stderr: string): string[] {
	return stderr
		.split("\n")
		.map(lastShown)
		.filter((said) => said !== undefined);
}

// git prefixes each "\r"-ended part of a server line too, and a terminal shows only
// the last, since each overwrites the one before: a hook's progress counter.
function lastShown(line: string): string | undefined {
	return line
		.split("\r")
		.map((part) => SERVER_LINE.exec(part)?.[1])
		.filter((said) => said !== undefined)
		.at(-1);
}
