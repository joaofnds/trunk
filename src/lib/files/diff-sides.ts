import type { RevSpec } from "../command-arguments.js";
import type { CommitDetail } from "../command-replies.js";
import type { PanelDiffKind } from "./diff-kind.js";

export interface DiffSides {
	readonly before: RevSpec;
	readonly after: RevSpec;
}

interface DiffSource {
	readonly kind: PanelDiffKind;
	readonly commit: Pick<CommitDetail, "oid" | "parent_oids"> | null;
	/** Null where a comparison starts from nothing, as a range that includes
	 *  the root commit does. Left out, a commit is compared with its parent. */
	readonly compareBaseOid?: string | null | undefined;
}

export function sidesOf({
	kind,
	commit,
	compareBaseOid,
}: DiffSource): DiffSides {
	switch (kind) {
		// A file opened whole is no change: with the same version on both sides the
		// renderer prints it as it stands.
		case "current_file":
			return {
				before: { type: "workingTree" },
				after: { type: "workingTree" },
			};
		case "unstaged":
			return { before: { type: "index" }, after: { type: "workingTree" } };
		case "staged":
			return { before: { type: "head" }, after: { type: "index" } };
		case "commit":
			return {
				before: commitOrEmpty(
					compareBaseOid === undefined
						? commit?.parent_oids[0]
						: compareBaseOid,
				),
				after: commitOrEmpty(commit?.oid),
			};
	}
}

function commitOrEmpty(oid: string | null | undefined): RevSpec {
	return oid ? { type: "commit", oid } : { type: "empty" };
}
