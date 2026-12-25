import type { ComponentProps } from "svelte";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import { columnsHiding } from "./graph-columns.js";
import type GraphOnPages from "./graph-on-pages.svelte";
import { idleRemote } from "./remote-state.js";
import { noReviewCounts } from "./review-props.js";
import { NOTHING_CHANGED } from "./wip-stats.js";

export function graphProps(
	repoPath: string,
): ComponentProps<typeof GraphOnPages> {
	return {
		repoPath,
		headBranch: null,
		remoteState: idleRemote(),
		tabActive: true,
		columnVisibility: columnsHiding(),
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

export function showingCommit(oid: string) {
	return { selectedCommitOid: oid, navigationCommitOid: oid };
}
