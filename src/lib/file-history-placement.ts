/** The pane beside the code, as the file history weighs taking it. */
export interface DetailPane {
	/** What the pane shows: a commit's details, a comparison, or the draft
	 *  with its staging controls. */
	readonly holds: "commit" | "comparison" | "draft";
	/** False while the pane is collapsed or review mode hides it. */
	readonly open: boolean;
	/** In pixels. */
	readonly width: number;
	/** Whether the merge editor holds the code. */
	readonly resolvingConflict: boolean;
}

/** The narrowest pane a change's subject, author and date still read in. */
export const NARROWEST_BESIDE = 280;

/** Where a file's history opens: in the pane beside the code where that pane
 *  holds nothing the reader is in the middle of and has room for it, and below
 *  the code otherwise, so it never covers a draft, staging or a conflict. */
export function historyPlacement(pane: DetailPane): "beside" | "below" {
	if (!pane.open || pane.width < NARROWEST_BESIDE) return "below";
	if (pane.holds === "draft" || pane.resolvingConflict) return "below";

	return "beside";
}
