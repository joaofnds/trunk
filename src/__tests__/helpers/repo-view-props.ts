import type { ComponentProps } from "svelte";
import type RepoView from "../../components/repo/RepoView.svelte";
import { repoPanels } from "../../components/repo/repo-panels.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { WindowReview } from "../../lib/review/window-review.svelte.js";
import { ViewSettings } from "../../lib/view-settings.svelte.js";
import { FakePanes } from "./fake-panes.svelte.js";
import { aTabState } from "./tab-state.js";

type RepoViewProps = ComponentProps<typeof RepoView>;

const ignore = () => {};

export function repoViewProps(
	changed: Partial<RepoViewProps> = {},
): RepoViewProps {
	const { treeView, columnVisibility } = new ViewSettings();

	return {
		panels: repoPanels,
		repoPath: "/repo",
		tab: aTabState(),
		panes: new FakePanes(),
		tabActive: true,
		windowFocused: false,
		windowReview: new WindowReview(),
		contentMode: "hunk",
		diffPreferences: DiffPreferences.defaults(),
		treeView,
		columnVisibility,
		onready: ignore,
		oncontentmodechange: ignore,
		...changed,
	};
}
