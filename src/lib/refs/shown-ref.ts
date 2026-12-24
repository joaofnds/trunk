import type { TagName } from "../command-arguments.js";
import type { BranchName, RefLabel } from "../command-replies.js";
import type { OverlayRefPill } from "../types.js";

/** The ref a menu acts on. */
export interface MenuRef {
	readonly shown: string;
	/** Its full name. Git resolves a short one against the tags first, so a tag
	 *  that shares a branch's short name would take the branch's place. */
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

/** A branch or tag as the sidebar lists it. */
export type ListedRef = BranchRef | TagRef;

/** A ref drawn on a commit, as the actions on it need it. */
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

/** What a ref of `refType` shows is git's own name for it, without the folder it
 *  lives in, so a branch shows a branch's name and a tag a tag's. */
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

/** Whether a double-click on the ref checks it out. */
export function checksOut(ref: GraphRef): ref is BranchRef {
	return ref.refType === "LocalBranch" || ref.refType === "RemoteBranch";
}
