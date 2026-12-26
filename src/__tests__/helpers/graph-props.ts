import type { ComponentProps } from "svelte";
import { FakeGraphSelection } from "./fake-graph-selection.svelte.js";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import { FakeWipRow } from "./fake-wip-row.svelte.js";
import { columnsHiding } from "./graph-columns.js";
import type GraphOnPages from "./graph-on-pages.svelte";
import { idleRemote } from "./remote-state.js";

export function graphProps(
	repoPath: string,
): ComponentProps<typeof GraphOnPages> {
	return {
		repoPath,
		headBranch: null,
		remoteState: idleRemote(),
		tabActive: true,
		columnVisibility: columnsHiding(),
		commentTallies: { byCommit: new Map(), uncommitted: {} },
		onready: () => {},
		selection: new FakeGraphSelection(),
		onsearchleave: () => {},
		onrows: () => {},
		wipCount: 0,
		wip: new FakeWipRow(),
		changes: new FakeRepositoryChanges(),
		onopenrebaseeditor: () => {},
		onopenmessageeditor: async () => null,
		reviewComments: { oids: new Set(), activeReviewId: null },
		hiddenRefsKnown: true,
	};
}
