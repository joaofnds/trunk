import type { ComponentProps } from "svelte";
import type CommitGraph from "../../components/graph/CommitGraph.svelte";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";
import { noReviewCounts } from "./review-props.js";

/** What the graph of `repoPath` takes from the tab on screen, with a clean
 *  working tree, no commit selected and no review, and a sidebar and listeners
 *  that are ready. Nobody acts on what the graph asks for. */
export function graphOf(repoPath: string): ComponentProps<typeof CommitGraph> {
	return {
		repoPath,
		remoteState: createRemoteState(),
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
		wipStats: {
			modified: 0,
			new: 0,
			deleted: 0,
			renamed: 0,
			typechange: 0,
			conflicted: 0,
		},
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
