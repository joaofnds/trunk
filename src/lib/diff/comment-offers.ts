import type { DiffLine } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { ShownDiff } from "./shown-diff.svelte.js";

export type CommentOffer =
	| { readonly kind: "none" }
	| { readonly kind: "refused"; readonly reason: string }
	| { readonly kind: "open" };

/** Whether a comment can start on the file, on a hunk or the lines picked in
 *  it, and on lines of the file shown whole. */
export interface CommentOffers {
	readonly file: CommentOffer;
	readonly hunk: CommentOffer;
	readonly fullFile: CommentOffer;
}

interface CommentedDiff {
	/** False where the review keeps no comment on this diff. */
	readonly taken: boolean;
	readonly merge: boolean;
	readonly shown: Pick<ShownDiff, "kind" | "path" | "byteEscaped">;
}

interface KindAnchors {
	readonly file: boolean;
	readonly removedLines: boolean;
}

const ANCHORS: Readonly<Record<PanelDiffKind, KindAnchors>> = {
	commit: { file: true, removedLines: true },
	staged: { file: true, removedLines: true },
	unstaged: { file: true, removedLines: false },
	current_file: { file: false, removedLines: false },
};

const NONE: CommentOffer = { kind: "none" };
const OPEN: CommentOffer = { kind: "open" };

export function commentOffers({
	taken,
	merge,
	shown,
}: CommentedDiff): CommentOffers {
	if (!taken || shown.path === null) {
		return { file: NONE, hunk: NONE, fullFile: NONE };
	}

	const takesFile = ANCHORS[shown.kind].file;
	if (shown.byteEscaped) {
		return {
			file: takesFile ? refused("Comments require a UTF-8 file path") : NONE,
			hunk: NONE,
			fullFile: NONE,
		};
	}

	return {
		file: takesFile ? OPEN : NONE,
		hunk: merge
			? refused("Diff comments aren't available on merge commits")
			: OPEN,
		fullFile: OPEN,
	};
}

/** Removed lines are gone from the working tree, so a comment on them has
 *  nothing there to hold on to. */
export function takesRemovedLines(kind: PanelDiffKind): boolean {
	return ANCHORS[kind].removedLines;
}

export function takesNewComment(kind: PanelDiffKind, line: DiffLine): boolean {
	if (line.origin === "NoNewline") return false;

	return line.origin !== "Delete" || takesRemovedLines(kind);
}

function refused(reason: string): CommentOffer {
	return { kind: "refused", reason };
}
