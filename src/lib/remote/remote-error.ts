import type { TrunkError } from "../invoke.js";

export type RemoteOpKind = "push" | "pull" | "fetch";

export interface RemoteFailure {
	readonly kind: RemoteOpKind;
	readonly error: TrunkError;
}

export function remoteErrorMessage(
	error: TrunkError,
	kind: RemoteOpKind,
): string {
	const message = describeFailure(error, kind);
	const copy = describeSafetyCopy(error);
	if (copy === undefined) return message;

	const ended = message.trimEnd();
	const sentence = /[.!?]$/.test(ended) ? ended : `${ended}.`;
	return `${sentence} ${copy}`;
}

function describeSafetyCopy(error: TrunkError): string | undefined {
	if (error.pull_safety_copy !== undefined) {
		return `Trunk also kept a copy of your changes from before the pull in the stash, named “${error.pull_safety_copy}”.`;
	}

	if (error.pull_safety_copy_refused !== undefined) {
		return `Trunk could not save a copy of your changes before the pull: ${withoutLooseEnd(error.pull_safety_copy_refused)}`;
	}

	return undefined;
}

/** libgit2 ends some messages with a colon and no cause after it. */
function withoutLooseEnd(message: string): string {
	return message.replace(/[:\s]+$/, "");
}

function describeFailure(error: TrunkError, kind: RemoteOpKind): string {
	switch (error.code) {
		case "auth_failure":
			return "Authentication failed. Check your SSH key or credential helper";
		case "non_fast_forward":
		case "push_lease_refused":
			return kind === "push"
				? "Push rejected because the remote has commits you don’t have locally"
				: "The remote has commits you don’t have locally";
		case "tag_exists":
			return "The remote already has a different tag of this name. Delete it from the remote first to replace it";
		case "no_upstream":
			return "This branch has no upstream on the remote";
		case "push_declined":
			return [
				"The remote refused this push because a branch protection rule or a server-side hook rejected it",
				...whatTheServerSaid(error.message),
			].join("\n");
		case "rebase_conflict":
			return "Pulled with rebase and stopped on a conflict. Resolve the conflicted files, then continue the rebase";
		case "merge_conflict":
			return "Pulled with a merge and stopped on a conflict. Resolve the conflicted files, then commit the merge";
		default:
			return error.message;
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
