import type { PanelDiffKind } from "./comment-matching.js";

// Mirrors the Rust `RevSpec` enum (serde tag "type", camelCase variants). Which
// version of a file to read.
export type RevSpec =
	| { type: "workingTree" }
	| { type: "index" }
	| { type: "head" }
	| { type: "empty" }
	| { type: "commit"; oid: string };

// The "after" side rev for an inline diff of the given kind.
export function afterRev(diffKind: PanelDiffKind, commitOid: string): RevSpec {
	switch (diffKind) {
		case "unstaged":
		case "current_file":
			return { type: "workingTree" };
		case "staged":
			return { type: "index" };
		case "commit":
			return { type: "commit", oid: commitOid };
	}
}

// Use the same base as the file list so renames resolve at the right revision.
// Only an ordinary commit omits the base. A range including the root explicitly
// compares against the empty tree, even when its target has a parent.
export function beforeRev(
	diffKind: PanelDiffKind,
	parentOid: string | null,
	compareBaseOid?: string | null,
): RevSpec {
	switch (diffKind) {
		// A current-file view is not a diff: both sides are the working tree, so
		// the renderer sees no change and prints the file as it stands.
		case "current_file":
			return { type: "workingTree" };
		case "unstaged":
			return { type: "index" };
		case "staged":
			return { type: "head" };
		case "commit": {
			const oid = compareBaseOid === undefined ? parentOid : compareBaseOid;
			return oid ? { type: "commit", oid } : { type: "empty" };
		}
	}
}
