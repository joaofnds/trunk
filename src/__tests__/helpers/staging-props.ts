import type { ComponentProps } from "svelte";
import type StagingPanel from "../../components/StagingPanel.svelte";
import { CommitFormSession } from "../../lib/commit-form-session.svelte.js";
import { MergePicksStore } from "../../lib/merge-picks.js";
import { createFakeReviewComments } from "./fake-review-comments.svelte.js";
import { noReviewCounts } from "./review-props.js";

export type StagingPanelProps = ComponentProps<typeof StagingPanel>;

/** What every staging panel mount passes. A test names only the props its
 *  behavior turns on. */
export function stagingPanelProps(
	props: Partial<StagingPanelProps> = {},
): StagingPanelProps {
	return {
		...noReviewCounts(),
		repoPath: "/repo",
		mergePicks: new MergePicksStore(),
		commitFormSession: new CommitFormSession(),
		reviewComments: createFakeReviewComments(),
		treeViewEnabled: false,
		selected: null,
		onfileselect: () => {},
		onfileadvance: () => {},
		onstatuschange: () => {},
		ondraftsummaryfocuschange: () => {},
		ontreeviewtoggle: () => {},
		onopenmessageeditor: async () => null,
		onfilehistory: () => {},
		...props,
	};
}
