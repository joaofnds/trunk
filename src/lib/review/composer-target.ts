import type { PanelDiffKind } from "../files/diff-kind.js";
import type { CapturedLines } from "./diff-anchor.js";

export type ReviewComposerMode = "diff" | "full-file";

interface NormalCommitComposerTarget {
	readonly context: "normal";
	readonly kind: "commit";
	readonly commitOid: string;
	readonly filePath: string | null;
}

interface NormalWorkingComposerTarget {
	readonly context: "normal";
	readonly kind: Exclude<PanelDiffKind, "commit">;
	readonly commitOid: null;
	readonly filePath: string | null;
}

interface RebaseCommitComposerTarget {
	readonly context: "rebase";
	readonly kind: "commit";
	readonly commitOid: string;
	readonly filePath: string | null;
}

export type ReviewComposerTarget =
	| NormalCommitComposerTarget
	| NormalWorkingComposerTarget
	| RebaseCommitComposerTarget;

/** Null for a commit that has not loaded. */
export function diffComposerTarget({
	kind,
	commitOid,
	filePath,
}: {
	readonly kind: PanelDiffKind;
	readonly commitOid: string | null;
	readonly filePath: string | null;
}): ReviewComposerTarget | null {
	if (kind !== "commit") {
		return { context: "normal", kind, commitOid: null, filePath };
	}

	if (commitOid === null) return null;

	return { context: "normal", kind, commitOid, filePath };
}

export function reviewComposerTargetsEqual(
	left: ReviewComposerTarget | null,
	right: ReviewComposerTarget | null,
): boolean {
	return (
		left?.context === right?.context &&
		left?.kind === right?.kind &&
		left?.commitOid === right?.commitOid &&
		left?.filePath === right?.filePath
	);
}

export interface ReviewComposerCapture extends CapturedLines {
	readonly wholeFile: boolean;
}
