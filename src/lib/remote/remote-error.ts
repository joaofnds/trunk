import type { TrunkError } from "../trunk-error.js";
import { withSafetyCopy } from "./safety-copy.js";

export type RemoteOpKind = "push" | "pull" | "fetch";

export function remoteErrorMessage(
	error: TrunkError,
	kind: RemoteOpKind,
): string {
	return withSafetyCopy(describeFailure(error, kind), error.pullSafetyCopy);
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
