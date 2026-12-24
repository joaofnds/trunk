import type { TagName } from "../command-arguments.js";
import type { BranchName, RefLabel } from "../command-replies.js";
import type { OverlayRefPill } from "../types.js";

export interface MenuRef {
	readonly shown: string;
	/** Git resolves a short name against the tags first, so a tag that shares
	 *  a branch's short name would take the branch's place. */
	readonly refName: string;
}

interface NamedRef extends MenuRef {
	readonly isHead: boolean;
}

export interface LocalBranchRef extends NamedRef {
	readonly refType: "LocalBranch";
	readonly shown: BranchName;
}

export interface RemoteBranchRef extends NamedRef {
	readonly refType: "RemoteBranch";
}

export interface TagRef extends NamedRef {
	readonly refType: "Tag";
	readonly shown: TagName;
}

interface StashRef extends NamedRef {
	readonly refType: "Stash";
}

export type BranchRef = LocalBranchRef | RemoteBranchRef;

export type ListedRef = BranchRef | TagRef;

export type GraphRef = ListedRef | StashRef;

export function refOfPill(pill: OverlayRefPill): GraphRef {
	return shownRef(pill.refType, {
		refName: pill.name,
		shown: pill.label,
		isHead: pill.isHead,
	});
}

export function refOfLabel(label: RefLabel): GraphRef {
	return shownRef(label.ref_type, {
		refName: label.name,
		shown: label.short_name,
		isHead: label.is_head,
	});
}

/** What a ref shows is git's own name for it, without the folder it lives
 *  in. */
function shownRef(refType: RefLabel["ref_type"], ref: NamedRef): GraphRef {
	switch (refType) {
		case "LocalBranch":
			return { ...ref, refType, shown: ref.shown as BranchName };
		case "Tag":
			return tagRef(ref);
		default:
			return { ...ref, refType };
	}
}

export function tagRef(ref: NamedRef): TagRef {
	return { ...ref, refType: "Tag", shown: ref.shown as TagName };
}

export function checksOut(ref: GraphRef): ref is BranchRef {
	return ref.refType === "LocalBranch" || ref.refType === "RemoteBranch";
}
