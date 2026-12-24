import type { ComponentProps } from "svelte";
import type CommitGraph from "../../components/graph/CommitGraph.svelte";
import { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import { noReviewCounts } from "./review-props.js";
import { NOTHING_CHANGED } from "./wip-stats.js";

/** What the graph of `repoPath` takes from the tab on screen, with a clean
 *  working tree, no commit selected and no review, and a sidebar and listeners
 *  that are ready. Nobody acts on what the graph asks for. */
export function graphOf(repoPath: string): ComponentProps<typeof CommitGraph> {
	return {
		repoPath,
		headBranch: undefined,
		cachedGraphRevision: undefined,
		remoteState: new RemoteState(),
		tabActive: true,
		...noReviewCounts(),
		onready: () => {},
		oncommitselect: () => {},
		oncomparecommits: () => {},
		oncommitnavigate: () => {},
		onsearchleave: () => {},
		snapshotNavigationIntent: () => () => true,
		oncommitschange: () => {},
		wipCount: 0,
		wipMessage: "",
		wipStats: NOTHING_CHANGED,
		onWipClick: () => {},
		onFocusDraftSummary: () => {},
		draftSummaryFocused: false,
		refreshSignal: 0,
		consumedRefreshSignal: 0,
		onrefreshconsumed: () => {},
		wipRefreshSignal: 0,
		refreshImmediately: false,
		selectedCommitOid: null,
		navigationCommitOid: null,
		compareOids: new Set(),
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
		reviewComments: { oids: new Set(), activeReviewId: null },
		visibilityResolved: true,
		repoListenerSettled: true,
	};
}

/** What a graph takes while the details of the commit `oid` are shown. */
export function showingCommit(oid: string) {
	return { selectedCommitOid: oid, navigationCommitOid: oid };
}
