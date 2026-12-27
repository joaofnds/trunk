import type { ComponentProps } from "svelte";
import type ReviewPanel from "../../components/review/ReviewPanel.svelte";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { shownAtOnce } from "./review/shown-at-once.js";

type ReviewPanelProps = ComponentProps<typeof ReviewPanel>;

export function reviewPanelProps(
	props: Partial<ReviewPanelProps> & Pick<ReviewPanelProps, "reviewComments">,
): ReviewPanelProps {
	return {
		repoPath: "/repo",
		onjump: () => {},
		onjumptocommit: () => {},
		oncommentonfile: () => {},
		onopenfile: () => {},
		threadFilter: ALL_THREADS,
		onthreadfilterchange: () => {},
		editors: new ReviewEditorStore(shownAtOnce),
		windowFocused: false,
		keysActive: true,
		shown: true,
		headBranch: null,
		tabActive: true,
		reviewList: null,
		...props,
	};
}
