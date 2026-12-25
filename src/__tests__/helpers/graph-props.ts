import type { ComponentProps } from "svelte";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import type GraphOnPages from "./graph-on-pages.svelte";
import { idleRemote } from "./remote-state.js";
import { noReviewCounts } from "./review-props.js";
import { NOTHING_CHANGED } from "./wip-stats.js";

/** What the graph of `repoPath` takes from the tab on screen, with a clean
 *  working tree, no commit selected and no review, and a sidebar and listeners
 *  that are ready. Nobody acts on what the graph asks for. */
export function graphProps(
	repoPath: string,
): ComponentProps<typeof GraphOnPages> {
	return {
		repoPath,
		headBranch: null,
		remoteState: idleRemote(),
		tabActive: true,
		...noReviewCounts(),
		onready: () => {},
		oncommitselect: () => {},
		oncomparecommits: () => {},
		oncommitnavigate: () => {},
		onsearchleave: () => {},
		snapshotNavigationIntent: () => () => true,
		onrows: () => {},
		wipCount: 0,
		wipMessage: "",
		wipStats: NOTHING_CHANGED,
		onWipClick: () => {},
		onFocusDraftSummary: () => {},
		draftSummaryFocused: false,
		changes: new FakeRepositoryChanges(),
		selectedCommitOid: null,
		navigationCommitOid: null,
		compareOids: new Set(),
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
		reviewComments: { oids: new Set(), activeReviewId: null },
		hiddenRefsKnown: true,
	};
}

/** What a graph takes while the details of the commit `oid` are shown. */
export function showingCommit(oid: string) {
	return { selectedCommitOid: oid, navigationCommitOid: oid };
}
