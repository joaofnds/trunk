import type { ComponentProps } from "svelte";
import { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { NO_SNAPSHOTS } from "../../lib/review/review-store-read.js";
import { CommitFormSession } from "../../lib/staging/commit-form-session.svelte.js";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import { noReviewCounts } from "./review-props.js";
import type StagingOnTree from "./staging-on-tree.svelte";

export type StagingPanelProps = ComponentProps<typeof StagingOnTree>;

/** What every staging panel mount passes. A test names only the props its
 *  behavior turns on. */
export function stagingPanelProps(
	props: Partial<StagingPanelProps> = {},
): StagingPanelProps {
	return {
		...noReviewCounts(),
		repoPath: "/repo",
		changes: new FakeRepositoryChanges(),
		currentBranch: null,
		mergePicks: new MergePicksStore(),
		commitFormSession: new CommitFormSession(),
		snapshots: NO_SNAPSHOTS,
		treeViewEnabled: false,
		selected: null,
		onfileselect: () => {},
		onfileadvance: () => {},
		ondraftsummaryfocuschange: () => {},
		ontreeviewtoggle: () => {},
		onopenmessageeditor: async () => null,
		onfilehistory: () => {},
		...props,
	};
}
