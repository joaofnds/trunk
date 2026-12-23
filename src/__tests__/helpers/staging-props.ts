import type { ComponentProps } from "svelte";
import { vi } from "vitest";
import type StagingPanel from "../../components/StagingPanel.svelte";
import { CommitFormSession } from "../../lib/commit-form-session.svelte.js";
import { MergePicksStore } from "../../lib/merge-picks.js";
import { createFakeReviewComments } from "./fake-review-comments.svelte.js";
import { noReviewCounts } from "./review-props.js";

type StagingPanelProps = ComponentProps<typeof StagingPanel>;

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
		onfileselect: vi.fn(),
		onfileadvance: vi.fn(),
		onstatuschange: vi.fn(),
		ondraftsummaryfocuschange: vi.fn(),
		ontreeviewtoggle: vi.fn(),
		onopenmessageeditor: vi.fn().mockResolvedValue(null),
		onfilehistory: vi.fn(),
		...props,
	};
}
