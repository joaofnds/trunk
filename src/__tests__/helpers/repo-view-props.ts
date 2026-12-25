import type { ComponentProps } from "svelte";
import type RepoView from "../../components/repo/RepoView.svelte";
import { repoPanels } from "../../components/repo/repo-panels.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { FakePanes } from "./fake-panes.svelte.js";
import { idleRemote } from "./remote-state.js";

type RepoViewProps = ComponentProps<typeof RepoView>;

const ignore = () => {};

/** What the app hands a repository's view with nothing the user changed, except
 *  for what `changed` says. */
export function repoViewProps(
	changed: Partial<RepoViewProps> = {},
): RepoViewProps {
	return {
		panels: repoPanels,
		repoPath: "/repo",
		mergePicks: new MergePicksStore(),
		remoteState: idleRemote(),
		panes: new FakePanes(),
		tabActive: true,
		windowFocused: false,
		reviewActive: false,
		reviewThreadsHidden: false,
		threadFilter: ALL_THREADS,
		contentMode: "hunk",
		diffPreferences: DiffPreferences.defaults(),
		onready: ignore,
		ondirtychange: ignore,
		onrecoveryready: ignore,
		onthreadfilterchange: ignore,
		oncontentmodechange: ignore,
		onreviewpanelshowingchange: ignore,
		oncommentcountschange: ignore,
		onshownheadchange: ignore,
		onenterreview: ignore,
		onleavereview: ignore,
		...changed,
	};
}
