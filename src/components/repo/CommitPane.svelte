<script lang="ts">
import type { Snippet } from "svelte";
import { comparedSides, sidesOf } from "../../lib/files/diff-sides.js";
import { fileKey } from "../../lib/files/file-status.js";
import {
	type ChangedFile,
	type ShownFile,
	shownFileOf,
} from "../../lib/files/shown-file.js";
import type { CommitNavigation } from "../../lib/repo/commit-navigation.svelte.js";
import type { CommitSteps } from "../../lib/repo/commit-pager.js";
import type { CommitSelection } from "../../lib/repo/commit-selection.svelte.js";
import type { Comparison } from "../../lib/repo/comparison.svelte.js";
import CommitDetailLoading from "../commit/CommitDetailLoading.svelte";
import LazyView from "../LazyView.svelte";
import type { CommitDetailContext } from "./pane-context.js";
import type { CommitDetailPanel, repoPanels } from "./repo-panels.js";

interface Props {
	commit: CommitSelection;
	comparison: Comparison;
	navigation: CommitNavigation;
	panels: typeof repoPanels;
	DetailPanel: CommitDetailPanel | null;
	detailContext: CommitDetailContext;
	/** Whether J and K step through the history, which they do not while a review
	 *  moves between its threads on them. */
	stepKeys: boolean;
	onfilehistory: (shown: ShownFile) => void;
	children: Snippet;
}

const {
	commit,
	comparison,
	navigation,
	panels,
	DetailPanel,
	detailContext,
	stepKeys,
	onfilehistory,
	children,
}: Props = $props();

const details = $derived(commit.details);
const compared = $derived(comparison.details);
const steps: CommitSteps = $derived({
	shown: navigation.pager,
	from: navigation.requestedPager,
	keys: stepKeys,
	goTo: (oid) => void navigation.goTo(oid),
});

function pressCommitFileHistory(file: ChangedFile) {
	const detail = details.detail;
	if (detail === null) return;

	void navigation.openFile(fileKey(file));
	pressHistory(
		shownFileOf(sidesOf({ kind: "commit", commit: detail }), file, {
			ofCommit: true,
		}),
	);
}

function pressComparedFileHistory(file: ChangedFile) {
	const pair = compared.pair;
	if (pair === null) return;

	void navigation.openComparedFile(fileKey(file));
	pressHistory(shownFileOf(comparedSides(pair), file, { ofCommit: false }));
}

function pressHistory(shown: ShownFile | null) {
	if (shown !== null) onfilehistory(shown);
}
</script>

{#if compared.pair && compared.detail}
	{@const target = compared.detail}
	<LazyView
		load={panels.ComparePanel}
		label="comparison"
		oncancel={() => navigation.closeComparison()}
	>
		{#snippet children(ComparePanel)}
			<ComparePanel
				repoPath={detailContext.repoPath}
				treeViewEnabled={detailContext.treeViewEnabled}
				ontreeviewtoggle={detailContext.ontreeviewtoggle}
				base={compared.base}
				{target}
				stat={compared.stat}
				files={compared.files}
				selectedFile={comparison.diff.path}
				onfileselect={(path) => navigation.openComparedFile(path)}
				onfilehistory={pressComparedFileHistory}
				onswap={() => navigation.swapComparison()}
				onclose={() => navigation.closeComparison()}
			/>
		{/snippet}
	</LazyView>
{:else if commit.loadingOid}
	<CommitDetailLoading
		oid={commit.loadingOid}
		awaiting={commit.awaitedMachine}
		onclose={() => navigation.clear()}
		steps={{ ...steps, shown: steps.from }}
	/>
{:else if commit.oid && details.detail && DetailPanel}
	{@const commitDetail = details.detail}
	<DetailPanel
		{...detailContext}
		{commitDetail}
		stat={details.stat}
		files={details.files}
		selectedFile={commit.diff.path}
		onfileselect={(path) => navigation.openFile(path)}
		onfilehistory={pressCommitFileHistory}
		oncompareparent={(parentOid) =>
			navigation.compareParent({ mergeOid: commitDetail.oid, parentOid })}
		onclose={() => navigation.clear()}
		scrollPlaces={commit.scrollPlaces}
		{steps}
		onjump={(oid) => void navigation.jumpTo(oid)}
	/>
{:else}
	{@render children()}
{/if}
