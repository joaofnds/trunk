import type { Integration, Pulled } from "../command-replies.js";
import type { TrunkError } from "../trunk-error.js";
import {
	type RemoteOpKind,
	remoteErrorMessage,
	remoteErrorReport,
} from "./remote-error.js";
import { withSafetyCopy } from "./safety-copy.js";

export type RemoteNotice =
	| {
			readonly kind: "failed";
			readonly operation: RemoteOpKind;
			readonly error: TrunkError;
	  }
	| { readonly kind: "pulled"; readonly pulled: Pulled };

/** `null` for a pull that ended and has nothing to say about the user's changes. */
export function noticeOfPull(pulled: Pulled): RemoteNotice | null {
	if (pulled.outcome.kind !== "stopped" && pulled.safety_copy === null) {
		return null;
	}

	return { kind: "pulled", pulled };
}

export function noticeMessage(notice: RemoteNotice): string {
	switch (notice.kind) {
		case "failed":
			return remoteErrorMessage(notice.error, `Could not ${notice.operation}`);
		case "pulled":
			return withSafetyCopy(
				describeOutcome(notice.pulled.outcome),
				notice.pulled.safety_copy,
			);
	}
}

export function noticeAfterClose(
	notice: RemoteNotice,
	repoName: string,
): string {
	if (notice.kind === "failed") {
		return remoteErrorReport(
			notice.error,
			`Could not finish the ${notice.operation} from ${repoName} after its tab closed`,
		);
	}

	const { outcome, safety_copy } = notice.pulled;
	if (outcome.kind === "stopped") {
		return `The pull from ${repoName} stopped after its tab closed. ${noticeMessage(notice)}`;
	}

	return withSafetyCopy(
		`The pull from ${repoName} finished after its tab closed.`,
		safety_copy,
	);
}

export function reportsAStop(notice: RemoteNotice): boolean {
	return notice.kind === "pulled" && notice.pulled.outcome.kind === "stopped";
}

function describeOutcome(outcome: Integration): string {
	if (outcome.kind === "up_to_date") return "Already up to date.";

	if (outcome.kind === "landed") return "The pull finished.";

	return outcome.operation === "rebase"
		? "Pulled with rebase and stopped on a conflict. Resolve the conflicted files, then continue the rebase."
		: "Pulled with a merge and stopped on a conflict. Resolve the conflicted files, then commit the merge.";
}
